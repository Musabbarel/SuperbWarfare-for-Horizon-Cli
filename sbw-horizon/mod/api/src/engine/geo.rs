//! Bedrock `.geo.json` (format 1.12+) ve `.animation.json` okuyucu + mesh uretici.
//!
//! Koordinat kurali (GeckoLib / Blockbench ile ayni):
//! Bedrock dosyasindaki X ekseni Java model uzayina gore TERSTIR. Mesh uretilirken
//! her sey Java model uzayina cevrilir:
//!   * kup:   from.x = -(origin.x + size.x), from.y = origin.y, from.z = origin.z
//!   * pivot: (-px, py, pz)
//!   * rotasyon (derece): (-rx, -ry, rz); uygulama sirasi Z, sonra Y, sonra X
//!     (matris = Rz * Ry * Rx, yani vertekse once X donusu uygulanir).
//! Kemik pivotlari Bedrock'ta model uzayinda MUTLAKtir (ebeveyne gore degil); bu yuzden
//! dunya-model donusumu: once kupun kendi donusu, sonra kemikten koke dogru her kemigin
//! kendi pivotu etrafindaki donusu.
//! Cikti pozisyonlari blok birimindedir (piksel / 16), UV'ler 0..1'dir.
//!
//! Desteklenmeyenler: Molang ifadeleri (keyframe degeri `None`), `poly_mesh`, `locators`,
//! `bind_pose_rotation`, kemik `mirror`/`inflate`, per-face `material_instance`,
//! `texture_meshes`, coklu geometri dosyasinda yalnizca ilk geometri mesh'e cevrilir
//! (hepsi parse edilir).

use serde_json::Value;

#[derive(Debug)]
pub struct GeoError(pub String);

impl std::fmt::Display for GeoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "geo: {}", self.0)
    }
}
impl std::error::Error for GeoError {}

fn err<T>(m: impl Into<String>) -> Result<T, GeoError> {
    Err(GeoError(m.into()))
}

// ---------------------------------------------------------------------------
// Geometri veri modeli (Bedrock uzayinda, dosyadaki haliyle)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Geometry {
    pub identifier: String,
    pub texture_width: f32,
    pub texture_height: f32,
    pub bones: Vec<Bone>,
}

#[derive(Debug, Clone)]
pub struct Bone {
    pub name: String,
    /// Ebeveyn kemigin `Geometry::bones` icindeki indeksi (bulunamazsa / yoksa None).
    pub parent: Option<usize>,
    pub parent_name: Option<String>,
    pub pivot: [f32; 3],
    pub rotation: [f32; 3],
    pub cubes: Vec<Cube>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceUv {
    pub uv: [f32; 2],
    pub uv_size: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub enum CubeUv {
    /// Klasik kutu UV: sol-ust kose [u, v].
    Box([f32; 2]),
    /// Yuz basina UV; sira: `FACE_NAMES` (north, east, south, west, up, down). Eksik yuz = None.
    PerFace([Option<FaceUv>; 6]),
}

#[derive(Debug, Clone)]
pub struct Cube {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub uv: CubeUv,
    pub inflate: f32,
    pub rotation: [f32; 3],
    /// Rotasyon pivotu; dosyada yoksa kemik pivotu kullanilir (rotasyon da yoksa etkisiz).
    pub pivot: Option<[f32; 3]>,
    pub mirror: bool,
}

pub const FACE_NAMES: [&str; 6] = ["north", "east", "south", "west", "up", "down"];

impl Cube {
    /// Mesh'te bu kup icin uretilecek yuz sayisi.
    pub fn face_count(&self) -> usize {
        match &self.uv {
            CubeUv::Box(_) => 6,
            CubeUv::PerFace(f) => f.iter().filter(|x| x.is_some()).count(),
        }
    }
}

impl Geometry {
    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }
    pub fn cube_count(&self) -> usize {
        self.bones.iter().map(|b| b.cubes.len()).sum()
    }
}

// --- JSON yardimcilari -----------------------------------------------------

fn num(v: &Value) -> Option<f32> {
    match v {
        Value::Number(n) => n.as_f64().map(|x| x as f32),
        Value::String(s) => s.trim().parse::<f32>().ok(),
        _ => None,
    }
}

fn vec3(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    if a.len() < 3 {
        return None;
    }
    Some([num(&a[0])?, num(&a[1])?, num(&a[2])?])
}

fn vec2(v: Option<&Value>) -> Option<[f32; 2]> {
    let a = v?.as_array()?;
    if a.len() < 2 {
        return None;
    }
    Some([num(&a[0])?, num(&a[1])?])
}

/// Bir `.geo.json` icindeki tum geometrileri okur.
pub fn parse_geometry_file(json: &str) -> Result<Vec<Geometry>, GeoError> {
    let root: Value = serde_json::from_str(json).map_err(|e| GeoError(e.to_string()))?;
    let Some(list) = root.get("minecraft:geometry").and_then(|g| g.as_array()) else {
        return err("'minecraft:geometry' dizisi yok (1.12+ format bekleniyor)");
    };
    list.iter().map(parse_geometry).collect()
}

/// Dosyadaki ilk geometriyi okur.
pub fn parse_geometry_str(json: &str) -> Result<Geometry, GeoError> {
    parse_geometry_file(json)?
        .into_iter()
        .next()
        .ok_or_else(|| GeoError("bos geometri listesi".into()))
}

fn parse_geometry(g: &Value) -> Result<Geometry, GeoError> {
    let desc = g.get("description");
    let identifier = desc
        .and_then(|d| d.get("identifier"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let tw = desc.and_then(|d| d.get("texture_width")).and_then(num).unwrap_or(64.0);
    let th = desc.and_then(|d| d.get("texture_height")).and_then(num).unwrap_or(64.0);
    if tw <= 0.0 || th <= 0.0 {
        return err("texture_width/height pozitif olmali");
    }
    let mut bones = Vec::new();
    if let Some(arr) = g.get("bones").and_then(|b| b.as_array()) {
        for b in arr {
            bones.push(parse_bone(b)?);
        }
    }
    // ebeveyn adlarini indekse cevir
    let names: Vec<String> = bones.iter().map(|b| b.name.clone()).collect();
    for b in bones.iter_mut() {
        b.parent = b
            .parent_name
            .as_ref()
            .and_then(|p| names.iter().position(|n| n == p));
    }
    // dongu korumasi: dongu varsa ebeveyni kopar
    for i in 0..bones.len() {
        let mut cur = bones[i].parent;
        let mut steps = 0;
        while let Some(p) = cur {
            steps += 1;
            if p == i || steps > bones.len() {
                bones[i].parent = None;
                break;
            }
            cur = bones[p].parent;
        }
    }
    Ok(Geometry { identifier, texture_width: tw, texture_height: th, bones })
}

fn parse_bone(b: &Value) -> Result<Bone, GeoError> {
    let Some(name) = b.get("name").and_then(|n| n.as_str()) else {
        return err("kemik adi yok");
    };
    let mut cubes = Vec::new();
    if let Some(arr) = b.get("cubes").and_then(|c| c.as_array()) {
        for c in arr {
            cubes.push(parse_cube(c).map_err(|e| GeoError(format!("kemik '{name}': {}", e.0)))?);
        }
    }
    Ok(Bone {
        name: name.to_string(),
        parent: None,
        parent_name: b.get("parent").and_then(|p| p.as_str()).map(str::to_string),
        pivot: vec3(b.get("pivot")).unwrap_or([0.0; 3]),
        rotation: vec3(b.get("rotation")).unwrap_or([0.0; 3]),
        cubes,
    })
}

fn parse_cube(c: &Value) -> Result<Cube, GeoError> {
    let Some(origin) = vec3(c.get("origin")) else { return err("kup origin yok") };
    let Some(size) = vec3(c.get("size")) else { return err("kup size yok") };
    let uv = match c.get("uv") {
        Some(Value::Object(m)) => {
            let mut faces: [Option<FaceUv>; 6] = [None; 6];
            for (i, f) in FACE_NAMES.iter().enumerate() {
                if let Some(fv) = m.get(*f) {
                    if let Some(uv) = vec2(fv.get("uv")) {
                        // uv_size yoksa Bedrock varsayimi: 0 alan -> yine de yuz uretilir
                        let uv_size = vec2(fv.get("uv_size")).unwrap_or([0.0, 0.0]);
                        faces[i] = Some(FaceUv { uv, uv_size });
                    }
                }
            }
            CubeUv::PerFace(faces)
        }
        other => CubeUv::Box(vec2(other).unwrap_or([0.0, 0.0])),
    };
    Ok(Cube {
        origin,
        size,
        uv,
        inflate: c.get("inflate").and_then(num).unwrap_or(0.0),
        rotation: vec3(c.get("rotation")).unwrap_or([0.0; 3]),
        pivot: vec3(c.get("pivot")),
        mirror: c.get("mirror").and_then(|m| m.as_bool()).unwrap_or(false),
    })
}

// ---------------------------------------------------------------------------
// Mesh
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// Java model uzayi, blok birimi.
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// 0..1, v asagi dogru.
    pub uv: [f32; 2],
}

/// Tek yuz (dortgen). Kose sirasi disaridan bakinca saat yonu TERSI:
/// sol-ust, sol-alt, sag-alt, sag-ust.
#[derive(Debug, Clone, Copy)]
pub struct Quad {
    /// `Mesh::bones` indeksi (= `Geometry::bones` indeksi).
    pub bone: u16,
    /// 0..6, `FACE_NAMES` sirasi.
    pub face: u8,
    pub verts: [Vertex; 4],
}

#[derive(Debug, Clone)]
pub struct MeshBone {
    pub name: String,
    pub parent: Option<usize>,
    /// Java model uzayi, blok birimi.
    pub pivot: [f32; 3],
    /// Java kuralina cevrilmis dinlenme rotasyonu (radyan, uygulama Z-Y-X).
    pub rest_rotation: [f32; 3],
    /// Bu kemige ait `Mesh::quads` araligi.
    pub quads: std::ops::Range<usize>,
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub bones: Vec<MeshBone>,
    /// Kemik sirasina gore gruplanmis; `MeshBone::quads` ile dilimlenir.
    pub quads: Vec<Quad>,
}

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.quads.len() * 4
    }
    pub fn bone_quads(&self, bone: usize) -> &[Quad] {
        &self.quads[self.bones[bone].quads.clone()]
    }
    /// (min, max) blok biriminde. Bos mesh icin None.
    pub fn aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let mut it = self.quads.iter().flat_map(|q| q.verts.iter());
        let first = it.next()?.pos;
        let (mut lo, mut hi) = (first, first);
        for v in it {
            for k in 0..3 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        Some((lo, hi))
    }
}

type M3 = [[f32; 3]; 3];

fn mat_mul(a: &M3, b: &M3) -> M3 {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    r
}

fn mat_vec(m: &M3, v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Radyan cinsinden Java-kurali rotasyon -> matris (Rz * Ry * Rx).
pub fn rotation_matrix(r: [f32; 3]) -> [[f32; 3]; 3] {
    let (sx, cx) = r[0].sin_cos();
    let (sy, cy) = r[1].sin_cos();
    let (sz, cz) = r[2].sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    mat_mul(&rz, &mat_mul(&ry, &rx))
}

/// Bedrock derece rotasyonu -> Java radyan (x ve y isaret degistirir).
pub fn bedrock_rot_to_java(r: [f32; 3]) -> [f32; 3] {
    [-r[0].to_radians(), -r[1].to_radians(), r[2].to_radians()]
}

/// Bedrock nokta/pivot -> Java model uzayi (piksel).
pub fn bedrock_point_to_java(p: [f32; 3]) -> [f32; 3] {
    [-p[0], p[1], p[2]]
}

/// Pivot etrafinda donus (afin): p' = m (p - pivot) + pivot.
#[derive(Clone, Copy)]
struct Affine {
    m: M3,
    t: [f32; 3],
}

impl Affine {
    const ID: Affine = Affine { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    fn about(pivot: [f32; 3], rot_rad: [f32; 3]) -> Affine {
        if rot_rad == [0.0; 3] {
            return Affine::ID;
        }
        let m = rotation_matrix(rot_rad);
        let mp = mat_vec(&m, pivot);
        Affine { m, t: [pivot[0] - mp[0], pivot[1] - mp[1], pivot[2] - mp[2]] }
    }
    /// self(other(p))
    fn then_after(&self, other: &Affine) -> Affine {
        let m = mat_mul(&self.m, &other.m);
        let t0 = mat_vec(&self.m, other.t);
        Affine { m, t: [t0[0] + self.t[0], t0[1] + self.t[1], t0[2] + self.t[2]] }
    }
    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let r = mat_vec(&self.m, p);
        [r[0] + self.t[0], r[1] + self.t[1], r[2] + self.t[2]]
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-12 { [v[0] / l, v[1] / l, v[2] / l] } else { v }
}

/// Kutu UV duzeni (Bedrock serit duzeni; up/down yonelimi yaklasik), piksel: (u, v, genislik, yukseklik).
/// Negatif boyut = ayna. Sira FACE_NAMES.
fn box_uv_rects(uv: [f32; 2], size: [f32; 3], mirror: bool) -> [[f32; 4]; 6] {
    // Bedrock kutu UV'si tam sayi boyutlarla calisir (floor).
    let (w, h, d) = (size[0].floor(), size[1].floor(), size[2].floor());
    let (u, v) = (uv[0], uv[1]);
    let mut r = [
        [u + d, v + d, w, h],                 // north
        [u, v + d, d, h],                     // east
        [u + d + w + d, v + d, w, h],         // south
        [u + d + w, v + d, d, h],             // west
        [u + d, v, w, d],                     // up
        [u + d + w, v + d, w, -d],            // down (dikey ayna)
    ];
    if mirror {
        r.swap(1, 3);
        for f in r.iter_mut() {
            f[0] += f[2];
            f[2] = -f[2];
        }
    }
    r
}

/// Rest pozunda (kemik ve kup rotasyonlari uygulanmis) mesh uretir.
pub fn build_mesh(geo: &Geometry) -> Mesh {
    let n = geo.bones.len();
    // her kemigin dunya-model donusumu (Java uzayi, piksel)
    let local: Vec<Affine> = geo
        .bones
        .iter()
        .map(|b| Affine::about(bedrock_point_to_java(b.pivot), bedrock_rot_to_java(b.rotation)))
        .collect();
    let mut world: Vec<Option<Affine>> = vec![None; n];
    fn resolve(i: usize, geo: &Geometry, local: &[Affine], world: &mut Vec<Option<Affine>>) -> Affine {
        if let Some(a) = world[i] {
            return a;
        }
        let a = match geo.bones[i].parent {
            Some(p) => resolve(p, geo, local, world).then_after(&local[i]),
            None => local[i],
        };
        world[i] = Some(a);
        a
    }

    let (tw, th) = (geo.texture_width, geo.texture_height);
    let mut quads = Vec::new();
    let mut bones = Vec::with_capacity(n);
    for (bi, bone) in geo.bones.iter().enumerate() {
        let bw = resolve(bi, geo, &local, &mut world);
        let start = quads.len();
        for cube in &bone.cubes {
            let pivot = bedrock_point_to_java(cube.pivot.unwrap_or(bone.pivot));
            let ca = Affine::about(pivot, bedrock_rot_to_java(cube.rotation));
            let xf = bw.then_after(&ca);

            let inf = cube.inflate;
            let x0 = -(cube.origin[0] + cube.size[0]) - inf;
            let x1 = -cube.origin[0] + inf;
            let y0 = cube.origin[1] - inf;
            let y1 = cube.origin[1] + cube.size[1] + inf;
            let z0 = cube.origin[2] - inf;
            let z1 = cube.origin[2] + cube.size[2] + inf;
            // her yuz: [sol-ust, sag-ust, sag-alt, sol-alt] (disaridan bakista)
            let corners: [[[f32; 3]; 4]; 6] = [
                [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], // north (-z)
                [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], // east (+x)
                [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], // south (+z)
                [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], // west (-x)
                [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], // up (+y)
                [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], // down (-y)
            ];
            const NORMALS: [[f32; 3]; 6] = [
                [0.0, 0.0, -1.0],
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [-1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, -1.0, 0.0],
            ];
            let rects: [Option<[f32; 4]>; 6] = match &cube.uv {
                CubeUv::Box(uv) => box_uv_rects(*uv, cube.size, cube.mirror).map(Some),
                CubeUv::PerFace(f) => f.map(|o| o.map(|fu| [fu.uv[0], fu.uv[1], fu.uv_size[0], fu.uv_size[1]])),
            };
            for f in 0..6 {
                let Some([u, v, w, h]) = rects[f] else { continue };
                let tl = [u / tw, v / th];
                let tr = [(u + w) / tw, v / th];
                let br = [(u + w) / tw, (v + h) / th];
                let bl = [u / tw, (v + h) / th];
                let uvs = [tl, tr, br, bl];
                let nrm = normalize(mat_vec(&xf.m, NORMALS[f]));
                let mk = |k: usize| {
                    let p = xf.point(corners[f][k]);
                    Vertex { pos: [p[0] / 16.0, p[1] / 16.0, p[2] / 16.0], normal: nrm, uv: uvs[k] }
                };
                // CCW: sol-ust, sol-alt, sag-alt, sag-ust
                quads.push(Quad { bone: bi as u16, face: f as u8, verts: [mk(0), mk(3), mk(2), mk(1)] });
            }
        }
        let jp = bedrock_point_to_java(bone.pivot);
        bones.push(MeshBone {
            name: bone.name.clone(),
            parent: bone.parent,
            pivot: [jp[0] / 16.0, jp[1] / 16.0, jp[2] / 16.0],
            rest_rotation: bedrock_rot_to_java(bone.rotation),
            quads: start..quads.len(),
        });
    }
    Mesh { bones, quads }
}

// ---------------------------------------------------------------------------
// Animasyon (minimal)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
    Once,
    Loop,
    HoldOnLastFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lerp {
    Linear,
    CatmullRom,
    Step,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub time: f32,
    /// "post" degeri (veya duz deger). Herhangi bir bileseni Molang ise None.
    pub value: Option<[f32; 3]>,
    /// Ayrik "pre" degeri varsa (yoksa None; o zaman pre = value).
    pub pre: Option<[f32; 3]>,
    pub lerp: Lerp,
}

#[derive(Debug, Clone, Default)]
pub struct BoneAnim {
    pub bone: String,
    pub rotation: Vec<Keyframe>,
    pub position: Vec<Keyframe>,
    pub scale: Vec<Keyframe>,
}

#[derive(Debug, Clone)]
pub struct Animation {
    pub name: String,
    pub length: f32,
    pub loop_mode: LoopMode,
    pub bones: Vec<BoneAnim>,
}

/// Bir deger: [x,y,z] (sayi veya sayisal string) ya da tek skaler (3 eksene yayilir).
/// Molang ifadesi iceriyorsa None.
fn anim_vec(v: &Value) -> Option<[f32; 3]> {
    match v {
        Value::Array(a) if a.len() >= 3 => Some([num(&a[0])?, num(&a[1])?, num(&a[2])?]),
        Value::Array(a) if a.len() == 1 => num(&a[0]).map(|x| [x; 3]),
        Value::Number(_) | Value::String(_) => num(v).map(|x| [x; 3]),
        _ => None,
    }
}

fn parse_keyframe(time: f32, v: &Value) -> Keyframe {
    match v {
        Value::Object(m) => {
            let post = m.get("post").or_else(|| m.get("vector"));
            let lerp = match m.get("lerp_mode").and_then(|l| l.as_str()) {
                Some("catmullrom") => Lerp::CatmullRom,
                Some("step") => Lerp::Step,
                _ => Lerp::Linear,
            };
            let pre = m.get("pre").and_then(anim_vec);
            let value = post.and_then(anim_vec).or(pre);
            Keyframe { time, value, pre, lerp }
        }
        other => Keyframe { time, value: anim_vec(other), pre: None, lerp: Lerp::Linear },
    }
}

fn parse_channel(v: Option<&Value>) -> Vec<Keyframe> {
    let Some(v) = v else { return Vec::new() };
    match v {
        Value::Object(m) if !m.contains_key("post") && !m.contains_key("vector") && !m.contains_key("pre") => {
            let mut ks: Vec<Keyframe> = m
                .iter()
                .filter_map(|(t, kv)| t.trim().parse::<f32>().ok().map(|t| parse_keyframe(t, kv)))
                .collect();
            ks.sort_by(|a, b| a.time.total_cmp(&b.time));
            ks
        }
        // sabit kanal: tek keyframe t=0
        other => vec![parse_keyframe(0.0, other)],
    }
}

pub fn parse_animations_str(json: &str) -> Result<Vec<Animation>, GeoError> {
    let root: Value = serde_json::from_str(json).map_err(|e| GeoError(e.to_string()))?;
    let Some(anims) = root.get("animations").and_then(|a| a.as_object()) else {
        return err("'animations' nesnesi yok");
    };
    let mut out = Vec::with_capacity(anims.len());
    for (name, a) in anims {
        let loop_mode = match a.get("loop") {
            Some(Value::Bool(true)) => LoopMode::Loop,
            Some(Value::String(s)) if s == "hold_on_last_frame" => LoopMode::HoldOnLastFrame,
            Some(Value::String(s)) if s == "true" => LoopMode::Loop,
            _ => LoopMode::Once,
        };
        let mut bones = Vec::new();
        if let Some(bm) = a.get("bones").and_then(|b| b.as_object()) {
            for (bname, bv) in bm {
                bones.push(BoneAnim {
                    bone: bname.clone(),
                    rotation: parse_channel(bv.get("rotation")),
                    position: parse_channel(bv.get("position")),
                    scale: parse_channel(bv.get("scale")),
                });
            }
        }
        let length = a.get("animation_length").and_then(num).unwrap_or_else(|| {
            bones
                .iter()
                .flat_map(|b| b.rotation.iter().chain(&b.position).chain(&b.scale))
                .map(|k| k.time)
                .fold(0.0, f32::max)
        });
        out.push(Animation { name: name.clone(), length, loop_mode, bones });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Testler
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn extracted(rel: &str) -> Option<String> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../extracted/assets/superbwarfare")
            .join(rel);
        match std::fs::read_to_string(&p) {
            Ok(s) => Some(s),
            Err(_) => {
                eprintln!("atlandi: {} yok", p.display());
                None
            }
        }
    }

    const ONE_CUBE: &str = r#"{
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {"identifier": "geometry.t", "texture_width": 16, "texture_height": 16},
            "bones": [{"name": "b", "pivot": [0,0,0],
                "cubes": [{"origin": [0,0,0], "size": [2,4,2], "uv": [0,0]}]}]
        }]
    }"#;

    fn approx(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4)
    }

    #[test]
    fn one_bone_one_cube() {
        let g = parse_geometry_str(ONE_CUBE).unwrap();
        assert_eq!(g.bones.len(), 1);
        assert_eq!(g.texture_width, 16.0);
        let m = build_mesh(&g);
        assert_eq!(m.quads.len(), 6);
        assert_eq!(m.vertex_count(), 24);
        assert_eq!(m.bones[0].quads, 0..6);
        let (lo, hi) = m.aabb().unwrap();
        // x ekseni ters: Bedrock x 0..2 -> Java x -2..0
        assert!(approx(lo, [-2.0 / 16.0, 0.0, 0.0]), "{lo:?}");
        assert!(approx(hi, [0.0, 4.0 / 16.0, 2.0 / 16.0]), "{hi:?}");
        for q in &m.quads {
            // normal disari bakmali ve kose sirasi CCW olmali
            let c: Vec<[f32; 3]> = q.verts.iter().map(|v| v.pos).collect();
            let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
            let e2 = [c[2][0] - c[0][0], c[2][1] - c[0][1], c[2][2] - c[0][2]];
            let cr = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            let d = cr[0] * q.verts[0].normal[0] + cr[1] * q.verts[0].normal[1] + cr[2] * q.verts[0].normal[2];
            assert!(d > 0.0, "yuz {} ters sarim", FACE_NAMES[q.face as usize]);
            for v in &q.verts {
                assert!((0.0..=1.0).contains(&v.uv[0]) && (0.0..=1.0).contains(&v.uv[1]));
            }
        }
    }

    #[test]
    fn rotation_about_pivot_and_hierarchy() {
        // ebeveyn y ekseninde 90 derece (Bedrock) doner; cocuk kupu da tasinmali
        let j = r#"{"minecraft:geometry":[{"description":{"texture_width":16,"texture_height":16},
            "bones":[
              {"name":"p","pivot":[0,0,0],"rotation":[0,90,0]},
              {"name":"c","parent":"p","pivot":[0,0,0],
               "cubes":[{"origin":[0,0,4],"size":[1,1,1],
                 "uv":{"north":{"uv":[0,0],"uv_size":[1,1]},"up":{"uv":[1,0],"uv_size":[1,1]}}}]}]}]}"#;
        let g = parse_geometry_str(j).unwrap();
        assert_eq!(g.bones[1].parent, Some(0));
        let m = build_mesh(&g);
        assert_eq!(m.quads.len(), 2); // yalnizca tanimli yuzler
        assert_eq!(m.bone_quads(1).len(), 2);
        let (lo, hi) = m.aabb().unwrap();
        // Java uzayinda kup z=4..5 idi; Java y rotasyonu -90 derece: z -> -x yonune
        assert!(hi[0] <= -4.0 / 16.0 + 1e-4 && lo[0] >= -5.0 / 16.0 - 1e-4, "{lo:?} {hi:?}");
    }

    #[test]
    fn ak47_mesh() {
        let Some(s) = extracted("geo/ak_47.geo.json") else { return };
        let g = parse_geometry_str(&s).unwrap();
        assert!(!g.bones.is_empty());
        let expected_faces: usize = g.bones.iter().flat_map(|b| &b.cubes).map(|c| c.face_count()).sum();
        let m = build_mesh(&g);
        eprintln!(
            "AK-47: kemik={} kup={} yuz={} kose={} aabb={:?}",
            g.bones.len(),
            g.cube_count(),
            m.quads.len(),
            m.vertex_count(),
            m.aabb()
        );
        assert!(g.cube_count() > 0);
        assert_eq!(m.quads.len(), expected_faces);
        assert_eq!(m.bones.len(), g.bones.len());
        // kemik araliklari ardisik ve quad.bone ile tutarli
        for (i, b) in m.bones.iter().enumerate() {
            assert!(m.quads[b.quads.clone()].iter().all(|q| q.bone as usize == i));
        }
        for q in &m.quads {
            for v in &q.verts {
                assert!(v.pos.iter().all(|x| x.is_finite()));
                for t in v.uv {
                    assert!((-1e-5..=1.0 + 1e-5).contains(&t), "uv disarida: {t}");
                }
                let nl = v.normal.iter().map(|x| x * x).sum::<f32>();
                assert!((nl - 1.0).abs() < 1e-3);
            }
        }
        let (lo, hi) = m.aabb().unwrap();
        for k in 0..3 {
            let ext = hi[k] - lo[k];
            assert!(ext > 0.05 && ext < 8.0, "eksen {k} boyutu makul degil: {ext}");
        }
        // tufek uzun ekseni z olmali (Bedrock/Java'da namlu -z/+z)
        assert!(hi[2] - lo[2] > hi[1] - lo[1]);
    }

    #[test]
    fn ak47_animations() {
        let Some(s) = extracted("animations/ak_47.animation.json") else { return };
        let anims = parse_animations_str(&s).unwrap();
        let names: Vec<&str> = anims.iter().map(|a| a.name.as_str()).collect();
        eprintln!("animasyonlar: {names:?}");
        assert!(names.contains(&"animation.ak_47.idle"));
        assert!(names.contains(&"animation.ak_47.reload_empty"));
        let edit = anims.iter().find(|a| a.name == "animation.ak_47.edit").unwrap();
        assert!((edit.length - 0.4083).abs() < 1e-4);
        assert_eq!(edit.loop_mode, LoopMode::HoldOnLastFrame);
        let b0 = edit.bones.iter().find(|b| b.bone == "0").unwrap();
        assert_eq!(b0.rotation.len(), 6);
        assert!(b0.rotation.windows(2).all(|w| w[0].time <= w[1].time));
        assert_eq!(b0.rotation[1].value, Some([-13.37397, -18.59699, -1.83212]));
        let rh = edit.bones.iter().find(|b| b.bone == "Righthand").unwrap();
        assert_eq!(rh.scale.len(), 1);
        assert_eq!(rh.scale[0].value, Some([0.0; 3]));
        assert_eq!(anims.iter().find(|a| a.name.ends_with(".run")).unwrap().loop_mode, LoopMode::Loop);
    }

    #[test]
    fn molang_is_none() {
        let j = r#"{"animations":{"a":{"loop":true,"bones":{"x":{
            "rotation":{"0.0":["math.sin(q.anim_time*90)",0,0],"0.5":{"pre":[1,2,3],"post":[4,5,6],"lerp_mode":"catmullrom"}},
            "position":["1.5","2",3]}}}}}"#;
        let a = parse_animations_str(j).unwrap();
        assert_eq!(a[0].length, 0.5);
        let b = &a[0].bones[0];
        assert_eq!(b.rotation[0].value, None);
        assert_eq!(b.rotation[1].value, Some([4.0, 5.0, 6.0]));
        assert_eq!(b.rotation[1].pre, Some([1.0, 2.0, 3.0]));
        assert_eq!(b.rotation[1].lerp, Lerp::CatmullRom);
        assert_eq!(b.position[0].value, Some([1.5, 2.0, 3.0]));
    }
}

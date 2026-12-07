//! Faz 7: İstemci GPU efektleri (`RenderHooks::world_drawn`, wgpu 30).
//! 1) Gerçek FLIR Termal (mode=1) & NVG Gece Görüşü (mode=2) tam ekran post-processing shader pass'i.
//! 2) Instanced billboard GPU partikül sistemi (patlama alevi, duman, kıvılcım — derinlik testli).

use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering},
};
use std::time::Instant;

use horizon_client::mod_api::{RenderHooks, RenderNeedsEvent, WorldDrawn, WorldDrawnEvent, wgpu};

const MAX_PARTICLES: usize = 1024;
/// Her partikül için GPU instance boyutu: pos_size(vec4) + color(vec4) = 32 bayt.
const INSTANCE_STRIDE: u64 = 32;

const VISION_WGSL: &str = r#"
struct Uniforms {
    mode: f32,
    time: f32,
    width: f32,
    height: f32,
    depth_w: f32,
    depth_h: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var color_tex: texture_2d<f32>;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    var out: VsOut;
    let xy = p[vid];
    out.pos = vec4<f32>(xy, 0.0, 1.0);
    out.uv = vec2<f32>(xy.x * 0.5 + 0.5, 0.5 - xy.y * 0.5);
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let src = textureSample(color_tex, samp, in.uv);
    let dcoord = vec2<i32>(
        clamp(i32(in.uv.x * u.depth_w), 0, max(i32(u.depth_w) - 1, 0)),
        clamp(i32(in.uv.y * u.depth_h), 0, max(i32(u.depth_h) - 1, 0)),
    );
    // Horizon reversed-Z: 0.0 = gökyüzü, 1.0 = çok yakın.
    let depth = textureLoad(depth_tex, dcoord, 0).x;
    let luma = dot(src.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let centered = (in.uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(1.35, 1.0);
    let vig = clamp(1.0 - dot(centered, centered) * 0.65, 0.25, 1.0);
    let noise = (hash21(floor(in.uv * vec2<f32>(u.width, u.height)) + vec2<f32>(u.time * 13.7, u.time * 7.3)) - 0.5);

    if (u.mode < 1.5) {
        // FLIR White-Hot: gökyüzü soğuk koyu, yakın/parlak yüzeyler yüksek kontrastlı sıcak beyaz.
        let sky_mask = select(1.0, 0.18, depth <= 0.00001);
        let prox = clamp(pow(depth, 0.28), 0.0, 1.0);
        let heat = clamp((luma * 0.72 + prox * 0.42) * sky_mask + noise * 0.025, 0.0, 1.0);
        let c = smoothstep(0.06, 0.94, heat);
        // Hafif soğuk lacivert dip -> nötr gri -> sıcak parlak beyaz FLIR paleti.
        let cold = vec3<f32>(0.04, 0.07, 0.12);
        let mid  = vec3<f32>(0.42, 0.48, 0.52);
        let hot  = vec3<f32>(0.97, 0.99, 1.00);
        let flir = select(mix(cold, mid, c * 2.0), mix(mid, hot, (c - 0.5) * 2.0), c > 0.5);
        let scan = 1.0 - 0.05 * step(0.5, fract(in.uv.y * u.height * 0.25));
        return vec4<f32>(flir * scan * vig, 1.0);
    } else {
        // NVG: karanlık amplifikasyonu + yeşil fosfor + ince film greni + dairesel optik vinyet.
        let amp = clamp(pow(max(luma, 0.002), 0.52) * 1.65 + 0.05 + noise * 0.055, 0.0, 1.25);
        let nvg = vec3<f32>(0.12, 1.00, 0.22) * amp;
        let scan = 1.0 - 0.07 * step(0.5, fract(in.uv.y * u.height * 0.33));
        let tube = smoothstep(0.88, 0.42, length(centered));
        return vec4<f32>(nvg * scan * (0.35 + 0.65 * tube), 1.0);
    }
}
"#;

const PARTICLE_WGSL: &str = r#"
struct FrameUniforms {
    view_proj: mat4x4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    screen_depth: vec4<f32>, // width, height, depth_w, depth_h
};

@group(0) @binding(0) var<uniform> fu: FrameUniforms;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos_size: vec4<f32>,
    @location(1) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) depth: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: VsIn) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let c = corners[vid];
    let world_pos = inst.pos_size.xyz
        + fu.right.xyz * (c.x * inst.pos_size.w)
        + fu.up.xyz * (c.y * inst.pos_size.w);
    let clip = fu.view_proj * vec4<f32>(world_pos, 1.0);
    var out: VsOut;
    out.clip = clip;
    out.uv = c;
    out.color = inst.color;
    out.depth = clip.z / max(clip.w, 0.0001);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 > 1.0) {
        discard;
    }
    let su = in.clip.xy / max(fu.screen_depth.xy, vec2<f32>(1.0, 1.0));
    let dcoord = vec2<i32>(
        clamp(i32(su.x * fu.screen_depth.z), 0, max(i32(fu.screen_depth.z) - 1, 0)),
        clamp(i32(su.y * fu.screen_depth.w), 0, max(i32(fu.screen_depth.w) - 1, 0)),
    );
    // Reversed-Z: büyük değer daha yakın. Partikül sahnedeki bloktan arkadaysa atla.
    let scene_d = textureLoad(depth_tex, dcoord, 0).x;
    if (in.depth < scene_d) {
        discard;
    }
    let soft = pow(1.0 - r2, 1.35);
    return vec4<f32>(in.color.rgb, in.color.a * soft);
}
"#;

#[derive(Clone, Copy)]
struct Particle {
    pos: [f64; 3],
    vel: [f32; 3],
    size: f32,
    grow: f32,
    gravity: f32,
    drag: f32,
    color: [f32; 4],
    age: f32,
    life: f32,
}

struct ParticlePool {
    items: Vec<Particle>,
    last_tick: Instant,
    rng: u64,
}

impl ParticlePool {
    fn new() -> Self {
        Self { items: Vec::with_capacity(256), last_tick: Instant::now(), rng: 0x5B47_1337_9E37_79B9 }
    }

    fn next_f32(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.rng >> 40) as f32) / 16_777_216.0
    }

    fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    fn push(&mut self, p: Particle) {
        if self.items.len() >= MAX_PARTICLES {
            self.items.swap_remove(0);
        }
        self.items.push(p);
    }
}

struct GpuState {
    format: wgpu::TextureFormat,
    size: [u32; 2],
    copy_tex: wgpu::Texture,
    copy_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    vision_bgl: wgpu::BindGroupLayout,
    vision_pipe: wgpu::RenderPipeline,
    vision_ubuf: wgpu::Buffer,
    part_bgl: wgpu::BindGroupLayout,
    part_pipe: wgpu::RenderPipeline,
    part_ubuf: wgpu::Buffer,
    part_vbuf: wgpu::Buffer,
    start: Instant,
}

impl GpuState {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2]) -> Self {
        let (copy_tex, copy_view) = make_copy_tex(device, format, size);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sbw_fx_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let vision_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sbw_vision_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let vision_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sbw_vision_wgsl"),
            source: wgpu::ShaderSource::Wgsl(VISION_WGSL.into()),
        });
        let vision_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sbw_vision_pl"),
            bind_group_layouts: &[Some(&vision_bgl)],
            immediate_size: 0,
        });
        let vision_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sbw_vision_pipe"),
            layout: Some(&vision_pl),
            vertex: wgpu::VertexState {
                module: &vision_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &vision_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let vision_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sbw_vision_ubuf"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let part_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sbw_part_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let part_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sbw_part_wgsl"),
            source: wgpu::ShaderSource::Wgsl(PARTICLE_WGSL.into()),
        });
        let part_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sbw_part_pl"),
            bind_group_layouts: &[Some(&part_bgl)],
            immediate_size: 0,
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let part_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sbw_part_pipe"),
            layout: Some(&part_pl),
            vertex: wgpu::VertexState {
                module: &part_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &part_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let part_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sbw_part_ubuf"),
            size: 112, // mat4 (64) + right (16) + up (16) + screen_depth (16)
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let part_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sbw_part_vbuf"),
            size: MAX_PARTICLES as u64 * INSTANCE_STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            format,
            size,
            copy_tex,
            copy_view,
            sampler,
            vision_bgl,
            vision_pipe,
            vision_ubuf,
            part_bgl,
            part_pipe,
            part_ubuf,
            part_vbuf,
            start: Instant::now(),
        }
    }

    fn ensure_size(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.size != size && size[0] > 0 && size[1] > 0 {
            let (tex, view) = make_copy_tex(device, self.format, size);
            self.copy_tex = tex;
            self.copy_view = view;
            self.size = size;
        }
    }
}

fn make_copy_tex(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: [u32; 2],
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sbw_vision_copy"),
        size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn f32_bytes(slice: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(slice.as_ptr().cast::<u8>(), std::mem::size_of_val(slice)) }
}

pub struct RenderFx {
    vision_mode: AtomicU8,
    particles: Mutex<ParticlePool>,
    gpu: Mutex<Option<GpuState>>,
}

impl RenderFx {
    pub fn new() -> Self {
        Self {
            vision_mode: AtomicU8::new(0),
            particles: Mutex::new(ParticlePool::new()),
            gpu: Mutex::new(None),
        }
    }

    pub fn set_vision_mode(&self, mode: u8) {
        self.vision_mode.store(mode, Ordering::Relaxed);
    }

    pub fn spawn_blast(&self, pos: [f64; 3], radius: f32) {
        let mut pool = self.particles.lock().unwrap();
        let scale = (radius / 4.0).clamp(0.5, 2.8);
        // Parlak ateş çekirdeği
        for _ in 0..14 {
            let vx = pool.signed() * 4.5 * scale;
            let vy = (pool.next_f32() * 4.0 + 1.0) * scale;
            let vz = pool.signed() * 4.5 * scale;
            let life = 0.25 + pool.next_f32() * 0.35;
            let sz = (0.45 + pool.next_f32() * 0.55) * scale;
            let green = 0.58 + pool.next_f32() * 0.32;
            pool.push(Particle {
                pos,
                vel: [vx, vy, vz],
                size: sz,
                grow: 1.6 * scale,
                gravity: -1.5,
                drag: 0.90,
                color: [1.0, green, 0.14, 0.95],
                age: 0.0,
                life,
            });
        }
        // Yükselen koyu duman bulutu
        for _ in 0..18 {
            let vx = pool.signed() * 3.0 * scale;
            let vy = (pool.next_f32() * 3.2 + 1.2) * scale;
            let vz = pool.signed() * 3.0 * scale;
            let life = 0.9 + pool.next_f32() * 1.1;
            let g = 0.16 + pool.next_f32() * 0.16;
            let ox = f64::from(pool.signed()) * 0.4;
            let oz = f64::from(pool.signed()) * 0.4;
            let sz = (0.55 + pool.next_f32() * 0.6) * scale;
            pool.push(Particle {
                pos: [pos[0] + ox, pos[1] + 0.3, pos[2] + oz],
                vel: [vx, vy, vz],
                size: sz,
                grow: 1.2 * scale,
                gravity: 0.8,
                drag: 0.94,
                color: [g, g, g, 0.72],
                age: 0.0,
                life,
            });
        }
        // Hızlı kıvılcımlar
        for _ in 0..12 {
            let vx = pool.signed() * 11.0 * scale;
            let vy = (pool.next_f32() * 8.0 + 2.0) * scale;
            let vz = pool.signed() * 11.0 * scale;
            let life = 0.35 + pool.next_f32() * 0.4;
            pool.push(Particle {
                pos,
                vel: [vx, vy, vz],
                size: 0.11 * scale,
                grow: -0.05,
                gravity: -14.0,
                drag: 0.96,
                color: [1.0, 0.88, 0.42, 1.0],
                age: 0.0,
                life,
            });
        }
    }

    pub fn spawn_smoke(&self, pos: [f64; 3], count: usize) {
        let mut pool = self.particles.lock().unwrap();
        for _ in 0..count {
            let vx = pool.signed() * 1.8;
            let vy = 0.8 + pool.next_f32() * 1.6;
            let vz = pool.signed() * 1.8;
            let c = 0.72 + pool.next_f32() * 0.2;
            let ox = f64::from(pool.signed()) * 0.6;
            let oz = f64::from(pool.signed()) * 0.6;
            let sz = 0.7 + pool.next_f32() * 0.8;
            let life = 1.8 + pool.next_f32() * 1.6;
            pool.push(Particle {
                pos: [pos[0] + ox, pos[1] + 0.2, pos[2] + oz],
                vel: [vx, vy, vz],
                size: sz,
                grow: 0.85,
                gravity: 0.25,
                drag: 0.95,
                color: [c, c, c * 0.98, 0.55],
                age: 0.0,
                life,
            });
        }
    }

    pub fn spawn_spark(&self, pos: [f64; 3], count: usize) {
        let mut pool = self.particles.lock().unwrap();
        for _ in 0..count {
            let vx = pool.signed() * 5.0;
            let vy = 1.0 + pool.next_f32() * 4.0;
            let vz = pool.signed() * 5.0;
            let life = 0.18 + pool.next_f32() * 0.22;
            pool.push(Particle {
                pos,
                vel: [vx, vy, vz],
                size: 0.075,
                grow: -0.04,
                gravity: -12.0,
                drag: 0.95,
                color: [1.0, 0.82, 0.35, 0.95],
                age: 0.0,
                life,
            });
        }
    }

    fn draw_particles(&self, st: &GpuState, world: &mut WorldDrawn<'_>) {
        let mut inst_data: Vec<f32> = Vec::new();
        let count = {
            let mut pool = self.particles.lock().unwrap();
            let now = Instant::now();
            let dt = now.saturating_duration_since(pool.last_tick).as_secs_f32().clamp(0.0, 0.05);
            pool.last_tick = now;
            let drag_pow = dt * 20.0;
            let cam = world.camera;
            let mut alive = 0usize;
            pool.items.retain_mut(|p| {
                p.age += dt;
                if p.age >= p.life {
                    return false;
                }
                let d = p.drag.powf(drag_pow);
                p.vel[0] *= d;
                p.vel[1] = (p.vel[1] + p.gravity * dt) * d;
                p.vel[2] *= d;
                p.pos[0] += f64::from(p.vel[0] * dt);
                p.pos[1] += f64::from(p.vel[1] * dt);
                p.pos[2] += f64::from(p.vel[2] * dt);
                let t = (p.age / p.life).clamp(0.0, 1.0);
                let sz = (p.size + p.grow * p.age).max(0.01);
                let alpha = p.color[3] * (1.0 - t * t);
                let rx = (p.pos[0] - cam.x) as f32;
                let ry = (p.pos[1] - cam.y) as f32;
                let rz = (p.pos[2] - cam.z) as f32;
                inst_data.extend_from_slice(&[rx, ry, rz, sz, p.color[0], p.color[1], p.color[2], alpha]);
                alive += 1;
                true
            });
            alive.min(MAX_PARTICLES)
        };
        if count == 0 {
            return;
        }
        // Kamera sağ ve yukarı vektörleri: view_proj satırlarından (satır 0 ve satır 1).
        let vp = world.jittered;
        let cols = vp.to_cols_array_2d();
        let mut right = [cols[0][0], cols[1][0], cols[2][0]];
        let rl = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(1e-5);
        right = [right[0] / rl, right[1] / rl, right[2] / rl];
        let mut up = [cols[0][1], cols[1][1], cols[2][1]];
        let ul = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt().max(1e-5);
        up = [up[0] / ul, up[1] / ul, up[2] / ul];

        let mut udata = [0.0f32; 28];
        udata[0..16].copy_from_slice(&vp.to_cols_array());
        udata[16..20].copy_from_slice(&[right[0], right[1], right[2], 0.0]);
        udata[20..24].copy_from_slice(&[up[0], up[1], up[2], 0.0]);
        udata[24..28].copy_from_slice(&[
            world.size[0] as f32,
            world.size[1] as f32,
            world.depth_size[0] as f32,
            world.depth_size[1] as f32,
        ]);
        world.queue.write_buffer(&st.part_ubuf, 0, f32_bytes(&udata));
        world.queue.write_buffer(&st.part_vbuf, 0, f32_bytes(&inst_data[..count * 8]));

        let bg = world.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sbw_part_bg"),
            layout: &st.part_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: st.part_ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(world.depth) },
            ],
        });
        let mut pass = world.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sbw_gpu_particles"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: world.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&st.part_pipe);
        pass.set_bind_group(0, &bg, &[]);
        pass.set_vertex_buffer(0, st.part_vbuf.slice(..(count as u64 * INSTANCE_STRIDE)));
        pass.draw(0..6, 0..count as u32);
    }

    fn draw_vision(&self, st: &GpuState, world: &mut WorldDrawn<'_>, mode: u8) {
        world.encoder.copy_texture_to_texture(
            world.color.as_image_copy(),
            st.copy_tex.as_image_copy(),
            world.color.size(),
        );
        let t = st.start.elapsed().as_secs_f32();
        let udata = [
            f32::from(mode),
            t,
            world.size[0] as f32,
            world.size[1] as f32,
            world.depth_size[0] as f32,
            world.depth_size[1] as f32,
            0.0,
            0.0,
        ];
        world.queue.write_buffer(&st.vision_ubuf, 0, f32_bytes(&udata));
        let bg = world.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sbw_vision_bg"),
            layout: &st.vision_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&st.copy_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(world.depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&st.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: st.vision_ubuf.as_entire_binding() },
            ],
        });
        let mut pass = world.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sbw_vision_post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: world.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&st.vision_pipe);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl RenderHooks for RenderFx {
    fn render_needs(&self, event: &mut RenderNeedsEvent<'_>) {
        let vmode = self.vision_mode.load(Ordering::Relaxed);
        let has_p = !self.particles.lock().unwrap().items.is_empty();
        event.needs.world_depth |= vmode != 0 || has_p;
    }

    fn world_drawn(&self, event: &mut WorldDrawnEvent<'_, '_>) {
        let vmode = self.vision_mode.load(Ordering::Relaxed);
        let has_p = !self.particles.lock().unwrap().items.is_empty();
        if vmode == 0 && !has_p {
            return;
        }
        let world = &mut event.world;
        if world.size[0] == 0 || world.size[1] == 0 {
            return;
        }
        let mut guard = self.gpu.lock().unwrap();
        let rebuild = guard.as_ref().is_none_or(|g| g.format != world.color_format);
        if rebuild {
            *guard = Some(GpuState::new(world.device, world.color_format, world.size));
        }
        let st = guard.as_mut().unwrap();
        st.ensure_size(world.device, world.size);
        if has_p {
            self.draw_particles(st, world);
        }
        if vmode != 0 {
            self.draw_vision(st, world, vmode);
        }
    }
}

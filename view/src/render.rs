use super::*;
use bytemuck::{Pod, Zeroable, cast_slice};
use glam::Mat4;
use wgpu::*;
#[path = "compute.rs"]
mod compute;
#[path = "stereo.rs"]
pub mod stereo;

thread_local! {
    static CURRENT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
    static PREVIOUS:std::cell::Cell<(usize,usize)>=const{std::cell::Cell::new((0,0))};
}

pub const CLEAR: Color = Color {
    r: 0.004,
    g: 0.010,
    b: 0.019,
    a: 1.0,
};
const ATLAS: &[u8] = include_bytes!("../../dist/font.r8");
const TABLE: &[u8] = include_bytes!("../../dist/font.bin");
pub fn displayable(text: &str) -> bool {
    text.chars().all(|c| {
        TABLE
            .as_chunks::<5>()
            .0
            .binary_search_by_key(&(c as u32), |entry| {
                u32::from_le_bytes(entry[..4].try_into().unwrap())
            })
            .is_ok()
    })
}
const STRIDE: u32 = 48 * 32;
const HEIGHT: u32 = ATLAS.len() as u32 / STRIDE;
const MAX_VERTICES: usize = 131072;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    p: [f32; 3],
    color: [u8; 4],
    uv: [u16; 2],
}

fn vertex(p: Vec3, c: u32) -> Vertex {
    let [_, r, g, b] = c.to_be_bytes();
    Vertex {
        p: p.to_array(),
        color: [r, g, b, 0],
        uv: [0; 2],
    }
}

#[derive(Default)]
pub(crate) struct Mesh {
    solid: Vec<Vertex>,
    labels: Vec<Vertex>,
}
impl Mesh {
    pub(crate) fn translucent(&mut self, p: [Vec3; 3], color: u32) {
        self.solid.extend(p.map(|pos| {
            let mut v = vertex(pos, color);
            v.color[3] = 45;
            v
        }));
    }
    pub(crate) fn triangle(&mut self, p: [Vec3; 3], color: u32) {
        self.solid.extend(p.map(|v| vertex(v, color)))
    }
    pub(crate) fn quad(&mut self, p: [Vec3; 4], colors: [u32; 4]) {
        let [a, b, c, d] = std::array::from_fn(|i| vertex(p[i], colors[i]));
        self.solid.extend([a, b, c, a, c, d]);
    }
    pub(crate) fn text(&mut self, origin: Vec3, em: f32, max_width: f32, color: u32, text: &str) {
        let glyphs = text.chars().take(128).map(|c| {
            let entries = TABLE.as_chunks::<5>().0;
            // Table sorted by code point. ASCII is dense.
            let i = if c.is_ascii_graphic() || c == ' ' {
                c as usize - 32
            } else {
                entries
                    .binary_search_by_key(&(c as u32), |entry| {
                        u32::from_le_bytes(entry[..4].try_into().unwrap())
                    })
                    .unwrap_or(31)
            };
            (i, entries[i][4] as f32)
        });
        let width: f32 = glyphs.clone().map(|(_, w)| w).sum();
        let unit = (em / 40.).min(max_width / width);
        let mut x = -width * unit / 2.;
        for (i, w) in glyphs {
            if i != 0 {
                let mut v = vertex(origin, color);
                v.color[3] = 255;
                self.labels.extend(
                    [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)].map(|(u, t)| {
                        v.p[0] = origin.x + x + (w / 2. + (u - 0.5) * 48.) * unit;
                        v.p[1] = origin.y + (0.5 - t) * 48. * unit;
                        v.uv = [
                            (((i % 32) as f32 + u) / 32. * 65535.).round() as u16,
                            (((i / 32) as f32 + t) * 48. / HEIGHT as f32 * 65535.).round() as u16,
                        ];
                        v
                    }),
                );
            }
            x += unit * w;
        }
    }
}

/// Offline validation of the actual upload size, including labels.
#[cfg(not(target_os = "android"))]
pub fn upload_budget(s: &Scene) -> (usize, usize) {
    let mut m = Mesh::default();
    m.build(s);
    (m.solid.len() + m.labels.len(), MAX_VERTICES)
}
pub struct Renderer {
    label_start: usize,
    field: Option<compute::Field>,
    pipeline: RenderPipeline,
    eyes: [(Buffer, BindGroup); 2],
    first_upload: Option<Texture>,
    buffer: Buffer,
    mesh: Mesh,
}
impl Renderer {
    pub fn label_positions(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.mesh.solid[self.label_start..]
            .iter()
            .map(|v| Vec3::from_array(v.p))
    }
    pub fn budget() -> (usize, usize) {
        PREVIOUS.get()
    }
    pub fn count_draw(&self) {
        CURRENT.set(CURRENT.get() + 1);
    }
    pub fn has_field(&self) -> bool {
        self.field.as_ref().is_some_and(compute::Field::active)
    }
    pub fn compute(&mut self, pass: &mut ComputePass<'_>) {
        if let Some(field) = &mut self.field {
            field.encode(pass);
        }
    }
    pub fn draw_field(&self, pass: &mut RenderPass<'_>) {
        if self.field.as_ref().is_some_and(|f| f.draw(pass)) {
            self.count_draw();
        }
    }
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let shader = device.create_shader_module(include_wgsl!("lab.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Physics"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x3,1=>Unorm8x4,2=>Unorm16x2],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("Physics atlas"),
            size: Extent3d {
                width: STRIDE,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let atlas = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let eyes = std::array::from_fn(|_| {
            let buffer = device.create_buffer(&BufferDescriptor {
                label: None,
                size: 64,
                usage: BufferUsages::COPY_DST | BufferUsages::UNIFORM,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&atlas),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(&sampler),
                    },
                ],
            });
            (buffer, group)
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: (MAX_VERTICES * std::mem::size_of::<Vertex>()) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        Self {
            label_start: 0,
            field: compute::Field::new(device),
            pipeline,
            eyes,
            buffer,
            first_upload: Some(texture),
            mesh: Mesh::default(),
        }
    }
    pub fn prepare(&mut self, queue: &Queue, scene: &Scene, matrices: [Mat4; 2]) {
        let core = MAX_VERTICES * std::mem::size_of::<Vertex>() + ATLAS.len() + 128;
        let extra = if let Some(field) = &mut self.field {
            field.prepare(
                queue,
                scene
                    .board
                    .filter(|b| b.detail & 3 != 2)
                    .and_then(|b| b.wave),
            );
            compute::BYTES
        } else {
            0
        };
        PREVIOUS.set((CURRENT.replace(0), core + extra));
        if let Some(texture) = self.first_upload.take() {
            queue.write_texture(
                texture.as_image_copy(),
                ATLAS,
                TexelCopyBufferLayout {
                    bytes_per_row: Some(STRIDE),
                    ..Default::default()
                },
                texture.size(),
            );
        }
        for ((buffer, _), matrix) in self.eyes.iter().zip(matrices) {
            queue.write_buffer(buffer, 0, cast_slice(&matrix.to_cols_array()));
        }
        let m = &mut self.mesh;
        m.solid.clear();
        m.build(scene);
        self.label_start = m.solid.len();
        m.solid.append(&mut m.labels);
        assert!(m.solid.len() <= MAX_VERTICES);
        queue.write_buffer(&self.buffer, 0, cast_slice(&m.solid));
    }
    pub fn draw(&self, pass: &mut RenderPass<'_>, eye: usize) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.eyes[eye].1, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..self.mesh.solid.len() as u32, 0..1);
        self.count_draw();
        self.draw_field(pass);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::{Event, Snapshot, Track};
    #[test]
    fn full_recording_fits_both_tracks_and_seeks_outside_visible_window() {
        // Synthetic dense input for geometry bounds only.
        let history: Vec<_> = (0..=180 * HZ)
            .map(|tick| Snapshot {
                tick,
                ..Default::default()
            })
            .collect();
        let events: Vec<_> = (0..360)
            .map(|i| Event {
                tick: i * 120 + 60,
                time_s: i as f64 / 2. + 0.25,
                negative: i % 2 == 0,
                sample_id: i + 1,
                run_id: 1,
            })
            .collect();
        let b = Track {
            params: Params::default(),
            now: *history.last().unwrap(),
            history: &history,
            events: &events,
            gate: true,
            period: Some(1.),
            prediction: 1.,
        };
        let s = Scene {
            board: None,
            b,
            a: Some(b),
            ready: false,
            paused: true,
            reviewing: true,
            slow: false,
            example: true,
            trail: true,
            theory: true,
            guess: None,
            selected: [Some(355), Some(357)],
            message: "",
            hover: Some(Mark(359)),
            held: None,
            ray: Some((Vec3::Z, Vec3::ZERO)),
            scale: 0.62,
            left: true,
        };
        let mut mesh = Mesh::default();
        mesh.build(&s);
        let total = mesh.solid.len() + mesh.labels.len();
        assert!(total < MAX_VERTICES, "{total}");
        assert_eq!(window(&s), (156., 180.));
        assert!((seek(&s, center(&s, Seek(11.))) - 11.).abs() < 1e-5);
        assert!((seek(&s, center(&s, Mark(359))) - 179.75).abs() < 1e-5);
    }
}

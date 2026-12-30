//! Fixed-center two-resolution rendering. The periphery is sampled from a
//! reduced projection. A disjoint central rectangle, expanded to protect
//! text, is drawn at native resolution with the ordinary depth test.
//! Does not require or imply gaze tracking, VRS or native FB density maps.
use glam::{Mat4, Vec3};
#[cfg(not(target_os = "android"))]
use wgpu::*;
#[cfg(target_os = "android")]
use xr_runtime::wgpu::*;

const SHADER: &str = r#"
struct Pixel {
 @builtin(position) position: vec4f,
 @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i:u32) -> Pixel {
 let uv=vec2f(f32((i<<1u)&2u), f32(i&2u));
 return Pixel(vec4f(uv*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.),uv);
}
@group(0) @binding(0) var reduced: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@fragment fn fs(p:Pixel)->@location(0) vec4f {
 return textureSampleLevel(reduced,filtering,p.uv,0.);
}
"#;

struct Targets {
    size: [u32; 2],
    level: u8,
    format: TextureFormat,
    depth: TextureView,
    color: TextureView,
    group: BindGroup,
    pipeline: RenderPipeline,
}
impl Targets {
    fn new(device: &Device, size: [u32; 2], level: u8, format: TextureFormat) -> Self {
        let ratio = if level == 1 { 2 } else { 3 };
        let [width, height] = size.map(|x| x.div_ceil(ratio));
        let attachment = |format, usage| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("Physics fixed focus"),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let depth = attachment(TextureFormat::Depth32Float, TextureUsages::empty());
        let color = attachment(format, TextureUsages::TEXTURE_BINDING);
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Physics peripheral projection"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::Always),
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
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&color),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            depth,
            color,
            pipeline,
            group,
            size,
            level,
            format,
        }
    }
}

// Bounds are half open. Protect the whole label hull, including a 4px
// margin for bilinear glyph filtering. A near-plane crossing falls back.
fn protected(
    [w, h]: [u32; 2],
    level: u8,
    vp: Mat4,
    points: impl Iterator<Item = Vec3>,
) -> [u32; 4] {
    let m = if level == 1 { 5 } else { 4 };
    let mut b = [w / m, h / m, w - w / m, h - h / m];
    for p in points {
        let q = vp * p.extend(1.);
        if q.w <= 0. || !q.is_finite() {
            return [0, 0, w, h];
        }
        let x = (0.5 + q.x / q.w * 0.5) * w as f32;
        let y = (0.5 - q.y / q.w * 0.5) * h as f32;
        b[0] = b[0].min((x - 4.).floor() as u32);
        b[1] = b[1].min((y - 4.).floor() as u32);
        b[2] = b[2].max((x + 4.).ceil() as u32).min(w);
        b[3] = b[3].max((y + 4.).ceil() as u32).min(h);
    }
    b
}

#[derive(Default)]
pub(crate) struct Focus {
    targets: Option<Targets>,
    rect: [u32; 4],
    actual: [u8; 2],
}
impl Focus {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        encoder: &mut CommandEncoder,
        renderer: &view::Renderer,
        eye: usize,
        vp: Mat4,
        clear: Color,
        device: &Device,
        format: TextureFormat,
        size: [u32; 2],
        level: u8,
    ) -> bool {
        let [w, h] = size;
        let suitable = matches!(level, 1 | 2)
            && matches!(
                format,
                TextureFormat::Rgba8UnormSrgb
                    | TextureFormat::Rgba8Unorm
                    | TextureFormat::Bgra8UnormSrgb
            )
            && w.min(h) >= 256
            && w.max(h) <= device.limits().max_texture_dimension_2d;
        self.rect = if suitable {
            protected(size, level, vp, renderer.label_positions())
        } else {
            [0, 0, w, h]
        };
        let actual = if self.rect == [0, 0, w, h] { 0 } else { level };
        if self.actual[eye] != actual {
            self.actual[eye] = actual;
            log::info!(
                "Fixed center eye={eye} requested={level} actual={actual} native={:?}",
                self.rect
            );
        }
        if actual == 0 {
            if level == 0 {
                self.targets = None;
            }
            return false;
        }
        if self
            .targets
            .as_ref()
            .is_none_or(|r| r.size != size || r.level != level || r.format != format)
        {
            self.targets = Some(Targets::new(device, size, level, format));
        }
        let t = self.targets.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Physics peripheral pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &t.color,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(clear),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        renderer.draw(&mut pass, eye);
        true
    }
    pub(crate) fn periphery(&self, pass: &mut RenderPass<'_>) {
        let t = self
            .targets
            .as_ref()
            .expect("call prepare before periphery");
        pass.set_pipeline(&t.pipeline);
        pass.set_bind_group(0, &t.group, &[]);
        let [w, h] = t.size;
        let [x, y, r, b] = self.rect;
        for (xx, yy, ww, hh) in [
            (0, 0, w, y),
            (0, b, w, h - b),
            (0, y, x, b - y),
            (r, y, w - r, b - y),
        ] {
            if ww != 0 && hh != 0 {
                pass.set_scissor_rect(xx, yy, ww, hh);
                pass.draw(0..3, 0..1);
            }
        }
        pass.set_scissor_rect(x, y, r - x, b - y);
    }
}

#[cfg(test)]
#[test]
fn protect_labels_and_center() {
    let size = [1000, 1200];
    assert_eq!(
        protected(size, 2, Mat4::IDENTITY, std::iter::empty()),
        [250, 300, 750, 900]
    );
    let b = protected(
        size,
        1,
        Mat4::IDENTITY,
        [Vec3::new(-0.92, 0.96, 0.)].into_iter(),
    );
    assert!(b[0] <= 36 && b[1] <= 21 && b[2] == 800 && b[3] == 960);
    assert_eq!(
        protected(size, 1, Mat4::ZERO, [Vec3::ZERO].into_iter()),
        [0, 0, 1000, 1200]
    );
}

#[cfg(test)]
#[test]
#[ignore = "Requires host Vulkan; exercise both fixed center levels without image readback"]
fn render_evidence_focus() {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (dev, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut renderer = view::Renderer::new(&dev, format);
    let size = [768, 768];
    let view = |fmt| {
        dev.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: fmt,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
    };
    let color = view(format);
    let depth = view(TextureFormat::Depth32Float);
    let mut lab = crate::Lab::new(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/focus"),
        false,
    );
    lab.panel(protocol::Panel::Open(8));
    lab.rebuild();
    let start = lab.gallery.frame.readings.clone();
    let matrices = [-0.03, 0.03].map(|x| {
        Mat4::perspective_rh(1.6, 1., 0.05, 20.) * Mat4::from_translation(Vec3::new(x, 0., -2.5))
    });
    renderer.prepare(&queue, &lab.scene(), matrices);
    let mut focus = Focus::default();
    for level in [0, 1, 2] {
        let mut enc = dev.create_command_encoder(&Default::default());
        for (i, vp) in matrices.into_iter().enumerate() {
            let enabled = focus.prepare(
                &mut enc,
                &renderer,
                i,
                vp,
                view::CLEAR,
                &dev,
                format,
                size,
                level,
            );
            assert_eq!(enabled, level != 0);
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(view::CLEAR),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            if enabled {
                focus.periphery(&mut pass);
            }
            renderer.draw(&mut pass, i);
        }
        queue.submit([enc.finish()]);
        dev.poll(PollType::wait_indefinitely()).unwrap();
        assert_eq!(lab.gallery.frame.readings, start);
    }
}

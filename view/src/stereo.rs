//! Optional two-layer GPU projection. Both layers use the same immutable mesh.
//! Copy each layer with a full-screen pass into the XR-owned eye attachments.
use super::*;
use std::num::NonZeroU32;

pub struct Stereo {
    pipeline: RenderPipeline,
    group: BindGroup,
    matrices: Buffer,
    atlas: Option<Texture>,
    color: TextureView,
    depth: TextureView,
    resolve: RenderPipeline,
    layers: [BindGroup; 2],
}
impl Stereo {
    pub fn new(d: &Device, format: TextureFormat, [width, height]: [u32; 2]) -> Option<Self> {
        if !d.features().contains(Features::MULTIVIEW) || d.limits().max_multiview_view_count < 2 {
            return None;
        }
        let source = include_str!("lab.wgsl")
            .replace("vp: mat4x4f", "vp: array<mat4x4f,2>")
            .replace("fn vs(", "fn vs(@builtin(view_index) eye:u32,")
            .replace("vp *", "vp[eye] *");
        let shader = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Physics stereo"),
            source: ShaderSource::Wgsl(source.into()),
        });
        let blit = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Physics resolve"),
            source: ShaderSource::Wgsl(
                r#"
@group(0) @binding(0) var eye:texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
return vec4f(f32(i&1u)*4.-1.,f32(i>>1u)*4.-1.,0.,1.);
}
@fragment fn fs(@builtin(position) p:vec4f)->@location(0) vec4f{
return textureLoad(eye,vec2i(p.xy),0);
}
"#
                .into(),
            ),
        });
        let make = |sh: &ShaderModule, stereo: bool| {
            let layout = [Some(VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: VertexStepMode::Vertex,
                attributes: &vertex_attr_array![0=>Float32x3,1=>Unorm8x4,2=>Unorm16x2],
            })];
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("stereo layer"),
                layout: None,
                vertex: VertexState {
                    module: sh,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: if stereo { &layout } else { &[] },
                },
                primitive: Default::default(),
                multisample: Default::default(),
                depth_stencil: Some(DepthStencilState {
                    format: TextureFormat::Depth32Float,
                    depth_write_enabled: Some(stereo),
                    depth_compare: Some(if stereo {
                        CompareFunction::LessEqual
                    } else {
                        CompareFunction::Always
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                fragment: Some(FragmentState {
                    module: sh,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: stereo.then_some(BlendState::ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multiview_mask: if stereo { NonZeroU32::new(3) } else { None },
                cache: None,
            })
        };
        let pipeline = make(&shader, true);
        let resolve = make(&blit, false);
        let matrices = d.create_buffer(&BufferDescriptor {
            label: None,
            size: 128,
            usage: BufferUsages::COPY_DST | BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        let texture = |w, h, n, fmt, usage| {
            d.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: n,
                },
                format: fmt,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let atlas = texture(
            STRIDE,
            HEIGHT,
            1,
            TextureFormat::R8Unorm,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        );
        let filter = d.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: matrices.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&atlas.create_view(&Default::default())),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&filter),
                },
            ],
        });
        let target = texture(
            width,
            height,
            2,
            format,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        );
        let layers = std::array::from_fn(|i| {
            d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &resolve.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&target.create_view(
                        &TextureViewDescriptor {
                            dimension: Some(TextureViewDimension::D2),
                            base_array_layer: i as u32,
                            array_layer_count: Some(1),
                            ..Default::default()
                        },
                    )),
                }],
            })
        });
        let depth = texture(
            width,
            height,
            2,
            TextureFormat::Depth32Float,
            TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        Some(Self {
            pipeline,
            group,
            matrices,
            atlas: Some(atlas),
            color: target.create_view(&Default::default()),
            depth,
            resolve,
            layers,
        })
    }
    pub fn encode(
        &mut self,
        e: &mut CommandEncoder,
        q: &Queue,
        r: &Renderer,
        matrices: [Mat4; 2],
        clear: Color,
    ) {
        if let Some(t) = self.atlas.take() {
            q.write_texture(
                t.as_image_copy(),
                ATLAS,
                TexelCopyBufferLayout {
                    bytes_per_row: Some(STRIDE),
                    ..Default::default()
                },
                t.size(),
            );
        }
        q.write_buffer(
            &self.matrices,
            0,
            cast_slice(&matrices.map(|m| m.to_cols_array())),
        );
        let mut pass = e.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &self.color,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(clear),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            multiview_mask: NonZeroU32::new(3),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, r.buffer.slice(..));
        pass.draw(0..r.mesh.solid.len() as u32, 0..1);
        r.count_draw();
    }
    pub fn eye(&self, pass: &mut RenderPass<'_>, eye: usize) {
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &self.layers[eye], &[]);
        pass.draw(0..3, 0..1);
    }
}

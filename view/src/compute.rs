//! Additional WAV-01 samples on the GPU, interleaved with the CPU rows.
//! Encoded before both eye passes, on the caller's command stream. Queue
//! ordering and storage -> vertex barriers publish a single snapshot to both
//! eyes. No CPU readback, fence wait or independent queue submission.
use super::*;
const SEGMENTS: u32 = 30 * 28;
const VERTICES: u32 = SEGMENTS * 6;
const UNIFORM_BYTES: u64 = 32;
const DATA_BYTES: u64 = 2 * VERTICES as u64 * std::mem::size_of::<Vertex>() as u64;
pub(super) const BYTES: usize = (DATA_BYTES + UNIFORM_BYTES) as usize;

pub(super) struct Field {
    pipeline: ComputePipeline,
    group: BindGroup,
    uniform: Buffer,
    vertices: Buffer,
    pending: Option<(u64, u64)>,
    published: Option<(u64, u64)>,
    count: u32,
}
impl Field {
    pub(super) fn new(device: &Device) -> Option<Self> {
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage == 0
            || limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || u64::from(limits.max_storage_buffer_binding_size) < DATA_BYTES
        {
            return None;
        }
        let shader = device.create_shader_module(include_wgsl!("field.wgsl"));
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("WAV-01 interleaved rows"),
            layout: None,
            module: &shader,
            entry_point: Some("sample_field"),
            compilation_options: Default::default(),
            cache: None,
        });
        let buffer = |size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform = buffer(
            UNIFORM_BYTES,
            BufferUsages::COPY_DST | BufferUsages::UNIFORM,
        );
        let vertices = buffer(DATA_BYTES, BufferUsages::STORAGE | BufferUsages::VERTEX);
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: vertices.as_entire_binding(),
                },
            ],
        });
        Some(Self {
            pipeline,
            group,
            uniform,
            vertices,
            pending: None,
            published: None,
            count: 0,
        })
    }
    pub(super) fn prepare(&mut self, queue: &Queue, data: Option<(u64, u64, [f32; 6])>) {
        self.pending = None;
        self.published = None;
        if let Some((id, tick, [phase, a, b, layer, time, spin])) = data {
            self.pending = Some((id, tick));
            self.count = if layer == 1. { 2 * VERTICES } else { VERTICES };
            queue.write_buffer(
                &self.uniform,
                0,
                cast_slice(&[phase, a, b, layer, time, spin, 0., 0.]),
            );
        }
    }
    pub(super) fn active(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn encode(&mut self, pass: &mut ComputePass<'_>) {
        let Some(version) = self.pending else { return };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups((self.count / 6).div_ceil(64), 1, 1);
        self.published = Some(version);
    }
    pub(super) fn draw(&self, pass: &mut RenderPass<'_>) -> bool {
        if self.published.is_none() || self.pending != self.published {
            return false;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..self.count, 0..1);
        true
    }
}

//! Local read-only framebuffer stream to tools/observer.py via anonymous pipes.
//! No device connection, audio output, listening socket, or Android entry point.
use anyhow::Result;
use glam::Mat4;
use physics::desktop::Observer;
use std::io::{self, BufRead, Write};
use wgpu::*;

fn main() -> Result<()> {
    let mut model = Observer::open(&std::env::args().nth(1).unwrap_or_else(|| "MEC-01".into()))?;
    let mut out = io::stdout().lock();
    let adapter = pollster::block_on(Instance::default().request_adapter(&Default::default()));
    let Ok(adapter) = adapter else {
        for line in io::stdin().lock().lines() {
            let mut info = model.seek(line?.parse()?)?.2;
            info["bytes"] = 0.into();
            writeln!(out, "{info}")?;
            out.flush()?;
        }
        return Ok(());
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut renderer = view::Renderer::new(&device, format);
    const W: u32 = 1024;
    const H: u32 = 640;
    let size = Extent3d {
        width: W,
        height: H,
        depth_or_array_layers: 1,
    };
    let texture = |format, usage| {
        device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let color = texture(
        format,
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
    );
    let target = color.create_view(&Default::default());
    let depth = texture(
        TextureFormat::Depth32Float,
        TextureUsages::RENDER_ATTACHMENT,
    )
    .create_view(&Default::default());
    let staging = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (W * H * 4) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    for line in io::stdin().lock().lines() {
        let input = line?;
        let (s, bench, mut info) = model.seek(input.trim_start_matches("base ").parse()?)?;
        let vp = Mat4::perspective_rh(1.18, W as f32 / H as f32, 0.03, 60.);
        let matrices = [vp * bench; 2];
        renderer.prepare(&queue, &s, matrices);
        let mut encoder = device.create_command_encoder(&Default::default());
        let enhanced = renderer.has_field() && !input.starts_with("base ");
        info["extra_rows"] = enhanced.into();
        if enhanced {
            renderer.compute(&mut encoder.begin_compute_pass(&Default::default()));
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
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
            renderer.draw(&mut pass, 0);
        }
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &staging,
                layout: TexelCopyBufferLayout {
                    bytes_per_row: Some(W * 4),
                    ..Default::default()
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);

        let (tx, rx) = std::sync::mpsc::channel();
        staging.slice(..).map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(5)),
        })?;
        rx.recv_timeout(std::time::Duration::from_secs(1))??;
        let mut data = vec![];
        {
            let mut png = png::Encoder::new(&mut data, W, H);
            png.set_color(png::ColorType::Rgba);
            png.set_compression(png::Compression::Fast);
            png.write_header()?
                .write_image_data(&staging.slice(..).get_mapped_range()?)?;
        }
        staging.unmap();
        info["bytes"] = data.len().into();
        writeln!(out, "{info}")?;
        out.write_all(&data)?;
        out.flush()?;
    }
    Ok(())
}

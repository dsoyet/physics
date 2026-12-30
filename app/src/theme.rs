//! Rendering preferences. No measurement or model parameter lives here.
use super::Lab;
use glam::vec3;
use protocol::{Board, Panel, Tile};
use std::time::Instant;
#[derive(Default, Clone, Debug)]
pub(crate) struct Quality {
    open: bool,
    warm: bool,
    backing: bool,
    subdivision: u8,
    texture: u8,
    labels: u8,
}
fn tile(b: &mut Board, x: f32, y: f32, w: f32, title: impl Into<String>, k: Option<u8>) {
    b.tiles.push(Tile {
        at: vec3(x, y, 0.11),
        width: w,
        height: 0.12,
        text: title.into(),
        action: k.map(Panel::Quality),
        color: if k.is_some() { 0x62e4c6 } else { 0xd7e4fa },
    });
}
impl Quality {
    fn apply(&self, b: &mut Board) {
        b.detail = self.subdivision
            | ((self.warm as u8) << 2)
            | ((self.backing as u8) << 3)
            | (self.texture << 4);
        if self.labels == 1 {
            for t in &mut b.tiles {
                if t.action.is_none() && t.text.starts_with("模拟数据 · 已采") {
                    t.text = t.text.split("  /").next().unwrap_or_default().into();
                }
            }
        }
        if self.labels == 2 {
            let metrics = format!(
                "线段 {}    标记 {}    细分 {}",
                b.lines.len(),
                b.beads.len(),
                if self.subdivision == 1 && b.beads.len() > 500 {
                    "自动回退"
                } else {
                    "已应用"
                }
            );
            tile(b, -0.72, -1.14, 1.36, metrics, None);
        }
    }
}
impl Lab {
    pub(crate) fn theme_action(&mut self, k: u8) {
        let q = &mut self.quality;
        match k {
            0 => q.open = !q.open,
            1 => q.warm = !q.warm,
            2 => q.backing = !q.backing,
            3 => q.subdivision = (q.subdivision + 1) % 3,
            4 => q.texture = (q.texture + 1) % 3,
            5 => q.labels = (q.labels + 1) % 3,
            6 => *q = Quality::default(),
            _ => {}
        }
    }
    pub(crate) fn theme_tiles(&self, b: &mut Board) {
        let start = Instant::now();
        let q = &self.quality;
        if self.gallery.menu {
            if !q.open {
                tile(b, 1.10, -1.01, 0.86, "主题与画质", Some(0));
            } else {
                *b = Board {
                    replace: true,
                    ..Default::default()
                };
                tile(b, 0., 0.89, 2.8, "场景主题  /  绘制预算", None);
                for (i, s) in [
                    format!("主题    {}", if q.warm { "暖砂" } else { "深海" }),
                    format!("背景装饰    {}", if q.backing { "开启" } else { "关闭" }),
                    format!(
                        "标记细分    {}",
                        ["普通", "精细", "省电"][q.subdivision as usize]
                    ),
                    format!("背景纹理    {}", ["纯色", "低", "高"][q.texture as usize]),
                    format!(
                        "标签密度    {}",
                        ["普通", "精简", "附加统计"][q.labels as usize]
                    ),
                    "恢复默认".into(),
                ]
                .into_iter()
                .enumerate()
                {
                    tile(
                        b,
                        if i % 2 == 0 { -0.69 } else { 0.69 },
                        0.57 - (i / 2) as f32 * 0.18,
                        1.31,
                        s,
                        Some(i as u8 + 1),
                    );
                }
                // Preview the same bead tessellation used by the workbench.
                for i in 0..5 {
                    b.beads.push((
                        vec3((i as f32 - 2.) * 0.25, -0.06, 0.),
                        0.082,
                        if i % 2 == 0 { 0x51ccdb } else { 0xffbd58 },
                    ));
                }
                let (draws, bytes) = view::Renderer::budget();
                tile(
                    b,
                    0.,
                    -0.34,
                    3.,
                    format!(
                        "上一帧绘制 {draws} 次   顶点与字库等约 {:.2} MiB",
                        bytes as f64 / 1048576.
                    ),
                    None,
                );
                tile(
                    b,
                    0.,
                    -0.53,
                    3.1,
                    format!(
                        "主题装配 {} 微秒    关闭背景不影响实验刻度",
                        start.elapsed().as_micros()
                    ),
                    None,
                );
                tile(b, 0., -0.75, 1.14, "返回实验目录", Some(0));
            }
        }
        q.apply(b);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_are_presentation_only() {
        let mut b = Board {
            replace: true,
            ..Default::default()
        };
        b.beads.push((vec3(0.3, 0., 0.), 0.034, 0xffbbbb));
        tile(&mut b, 0., 0., 1., "距离 0.3 m", None);
        let before = b.beads.clone();
        let mut q = Quality {
            warm: true,
            backing: true,
            subdivision: 1,
            texture: 2,
            labels: 1,
            ..Default::default()
        };
        q.apply(&mut b);
        assert_eq!(b.detail, 45);
        q.backing = false;
        q.apply(&mut b);
        assert_eq!(b.beads, before);
        assert_eq!(b.tiles[0].text, "距离 0.3 m");
    }
}

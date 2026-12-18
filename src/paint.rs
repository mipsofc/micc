use super::*;
const RADIUS: i32 = 10;
const MASKS: &[u8] = include_bytes!("icons.bin");
impl Canvas {
    // Top-down 32-bit DIB. Flush pending GDI writes before blending into it.
    unsafe fn blend(&self, x: i32, y: i32, color: u32, alpha: u32) {
        if alpha == 0 || x < 0 || y < 0 || x >= self.3 || y >= self.4 {
            return;
        }
        let dest = self.2.add((y * self.3 + x) as usize);
        let rgb = color.swap_bytes() >> 8;
        let channel = |shift: u32| {
            ((((rgb >> shift) & 255) * alpha + ((*dest >> shift) & 255) * (255 - alpha) + 127)
                / 255)
                << shift
        };
        *dest = channel(0) | channel(8) | channel(16);
    }
    pub unsafe fn rounded(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let radius = RADIUS.min(w / 2).min(h / 2);
        if radius == 0 {
            return self.rect(x, y, w, h, c);
        }
        self.rect(x + radius, y, w - radius * 2, h, c);
        self.rect(x, y + radius, radius, h - radius * 2, c);
        self.rect(x + w - radius, y + radius, radius, h - radius * 2, c);
        GdiFlush();
        let r = radius as f32 * self.1;
        for sx in [false, true] {
            for sy in [false, true] {
                let cx = self.px(if sx { x + w - radius } else { x + radius });
                let cy = self.px(if sy { y + h - radius } else { y + radius });
                let xs = if sx {
                    cx..self.px(x + w)
                } else {
                    self.px(x)..cx
                };
                let ys = if sy {
                    cy..self.px(y + h)
                } else {
                    self.px(y)..cy
                };
                for j in ys {
                    for i in xs.clone() {
                        let d = ((i - cx) as f32 + 0.5).hypot((j - cy) as f32 + 0.5);
                        self.blend(i, j, c, ((r + 0.5 - d).clamp(0., 1.) * 255.) as u32);
                    }
                }
            }
        }
    }
    pub unsafe fn icon(&self, x: i32, y: i32, size: i32, c: u32, id: usize) {
        GdiFlush();
        let n = self.px(size).max(1) as usize;
        let mask = &MASKS[id * 96 * 96..];
        let sample = |v: usize| (v * 2 + 1) * 96 / (n * 8);
        for j in 0..n {
            for i in 0..n {
                let mut sum = 0u32;
                for b in 0..4 {
                    for a in 0..4 {
                        sum += mask[sample(j * 4 + b) * 96 + sample(i * 4 + a)] as u32;
                    }
                }
                self.blend(self.px(x) + i as i32, self.px(y) + j as i32, c, sum / 16);
            }
        }
    }
}
impl Canvas {
    pub unsafe fn highlight(&self, h: &studio::Hit) {
        GdiFlush();
        let (x, y, w, height) = (self.px(h.x), self.px(h.y), self.px(h.w), self.px(h.h));
        let r = self.px(RADIUS).min(w / 2).min(height / 2);
        for j in 0..height {
            let dy = (r - j.min(height - 1 - j)).max(0);
            let inset = r - ((r * r - dy * dy) as f32).sqrt().round() as i32;
            for i in inset..w - inset {
                self.blend(x + i, y + j, ACCENT, 18);
            }
        }
    }
}

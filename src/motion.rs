use super::*;
use std::time::Instant;

const TIMER: usize = 2;
fn ease(elapsed: f32, duration: f32) -> f32 {
    1. - (1. - (elapsed / duration).clamp(0., 1.)).powi(3)
}
pub struct Frame {
    pub canvas: Canvas,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.canvas.0, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.canvas.0);
        }
    }
}
impl Frame {
    pub unsafe fn render(u: &Ui, dc: HDC, scale: f32) -> Option<Self> {
        let mem = CreateCompatibleDC(dc);
        if mem.is_null() {
            return None;
        }
        let mut c = Canvas(mem, scale, nil(), 0, 0);
        let (a, b) = (c.px(928), c.px(616));
        let mut info = std::mem::zeroed::<BITMAPINFO>();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = a;
        info.bmiHeader.biHeight = -b;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = nil();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, nil(), 0);
        if bitmap.is_null() {
            DeleteDC(mem);
            return None;
        }
        c.2 = pixels.cast();
        c.3 = a;
        c.4 = b;
        let old = SelectObject(mem, bitmap);
        let frame = Self {
            canvas: c,
            bitmap,
            old,
        };
        let c = &frame.canvas;
        c.draw(u);
        if let Some(a) = u.hover.filter(|_| u.dropdown.is_none()) {
            if let Some(hit) = u.hits.borrow().iter().find(|hit| hit.action == a) {
                c.highlight(hit);
            }
        }
        c.dropdown(u);
        if let Some(t) = &u.transition {
            // Fade page content through charcoal so two headings never overlap.
            if t.page != u.page && a == t.before.canvas.3 && b == t.before.canvas.4 {
                let left = c.px(u.rail());
                let top = c.px(60);
                let height = c.px(564) - top;
                let phase = (t.start.elapsed().as_secs_f32() / t.duration).min(1.);
                if phase < 0.35 {
                    BitBlt(
                        mem,
                        left,
                        top,
                        a - left,
                        height,
                        t.before.canvas.0,
                        left,
                        top,
                        SRCCOPY,
                    );
                }
                let shade = if phase < 0.35 {
                    phase / 0.35
                } else {
                    1. - ease(phase - 0.35, 0.65)
                };
                let solid = CreateCompatibleDC(dc);
                let pixel = CreateCompatibleBitmap(dc, 1, 1);
                let saved = SelectObject(solid, pixel);
                SetPixel(solid, 0, 0, BG);
                AlphaBlend(
                    mem,
                    left,
                    top,
                    a - left,
                    height,
                    solid,
                    0,
                    0,
                    1,
                    1,
                    BLENDFUNCTION {
                        BlendOp: 0,
                        BlendFlags: 0,
                        SourceConstantAlpha: (shade * 255.) as u8,
                        AlphaFormat: 0,
                    },
                );
                SelectObject(solid, saved);
                DeleteObject(pixel);
                DeleteDC(solid);
                return Some(frame);
            }
            let alpha = ((1. - t.progress()) * 255.) as u8;
            let left = 0;
            if alpha > 0 && a == t.before.canvas.3 && b == t.before.canvas.4 {
                AlphaBlend(
                    mem,
                    left,
                    0,
                    a - left,
                    b,
                    t.before.canvas.0,
                    left,
                    0,
                    a - left,
                    b,
                    BLENDFUNCTION {
                        BlendOp: 0,
                        BlendFlags: 0,
                        SourceConstantAlpha: alpha,
                        AlphaFormat: 0,
                    },
                );
            }
        }
        Some(frame)
    }
}
pub struct Transition {
    before: Frame,
    start: Instant,
    duration: f32,
    page: usize,
    from_y: i32,
    from_rail: i32,
}
impl Transition {
    pub fn progress(&self) -> f32 {
        ease(self.start.elapsed().as_secs_f32(), self.duration)
    }
}
impl Ui {
    pub fn rail(&self) -> i32 {
        let end = if self.compact { 76 } else { 204 };
        match &self.transition {
            Some(t) => t.from_rail + ((end - t.from_rail) as f32 * t.progress()).round() as i32,
            None => end,
        }
    }
    pub fn nav_y(&self) -> i32 {
        let dest = 84 + self.page as i32 * 56;
        match &self.transition {
            Some(t) if t.page != self.page => {
                t.from_y + ((dest - t.from_y) as f32 * t.progress()).round() as i32
            }
            _ => dest,
        }
    }
    pub unsafe fn capture(&self, scale: f32) -> Option<Frame> {
        let mut animate = 1i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animate as *mut i32).cast(),
            0,
        );
        if animate == 0 || IsIconic(self.h) != 0 {
            return None;
        }
        let dc = GetDC(self.h);
        let frame = Frame::render(self, dc, scale);
        ReleaseDC(self.h, dc);
        frame
    }
    pub unsafe fn animate(&mut self, before: Frame, page: usize, from_y: i32, from_rail: i32) {
        let duration = if page != self.page || from_rail != if self.compact { 76 } else { 204 } {
            0.22
        } else {
            0.15
        };
        if SetTimer(self.h, TIMER, 16, None) != 0 {
            self.transition = Some(Transition {
                before,
                start: Instant::now(),
                duration,
                page,
                from_y,
                from_rail,
            });
        }
    }
    pub unsafe fn advance(&mut self) {
        if self
            .transition
            .as_ref()
            .is_none_or(|t| t.start.elapsed().as_secs_f32() >= t.duration)
        {
            self.transition = None;
            KillTimer(self.h, TIMER);
        }
    }
}
#[test]
fn easing_is_bounded() {
    assert_eq!(ease(0., 0.2), 0.);
    assert_eq!(ease(0.1, 0.2), 0.875);
    assert_eq!(ease(0.3, 0.2), 1.);
}

use super::*;
const ROW: i32 = 40;
pub struct List {
    device: Option<usize>,
    x: i32,
    y: i32,
    width: i32,
    count: usize,
    rows: usize,
    first: usize,
    focus: usize,
    selected: usize,
}
impl List {
    fn row(&self, x: i32, y: i32) -> Option<usize> {
        if !(self.x + 4..self.x + self.width - 4).contains(&x)
            || !(self.y + 6..self.y + 6 + ROW * self.rows as i32).contains(&y)
        {
            return None;
        }
        Some(self.first + ((y - self.y - 6) / ROW) as usize)
    }
    fn reveal(&mut self) {
        self.first = self
            .first
            .min(self.focus)
            .max((self.focus + 1).saturating_sub(self.rows));
    }
}
impl Ui {
    pub fn open_list(&mut self, device: Option<usize>, x: i32, y: i32) {
        let hits = self.hits.borrow();
        let Some(field) = hits.iter().rev().find(|h| h.contains(x, y)) else {
            return;
        };
        let (count, selected) =
            device.map_or((4, self.board.page), |i| (self.dev[i].len(), self.sel[i]));
        if count == 0 {
            return;
        }
        let top = field.y + field.h + 6;
        let rows = count.min(((606 - top - 12) / ROW) as usize).min(8);
        let mut list = List {
            device,
            x: field.x,
            y: top,
            width: field.w,
            count,
            selected,
            focus: selected,
            first: 0,
            rows,
        };
        list.reveal();
        self.dropdown = Some(list);
    }
    pub unsafe fn dropdown_event(&mut self, m: u32, w: usize, x: i32, y: i32) -> bool {
        let list = self.dropdown.as_mut().unwrap();
        let choice = match m {
            WM_MOUSEMOVE => {
                if let Some(i) = list.row(x, y) {
                    list.focus = i;
                }
                return true;
            }
            WM_MOUSEWHEEL => {
                let delta = (w >> 16) as i16;
                list.first = if delta > 0 {
                    list.first.saturating_sub(1)
                } else {
                    (list.first + 1).min(list.count - list.rows)
                };
                list.focus = list.focus.clamp(list.first, list.first + list.rows - 1);
                return true;
            }
            WM_KEYDOWN => match w {
                13 => Some(list.focus),
                27 => None,
                38 | 40 | 36 | 35 => {
                    list.focus = match w {
                        38 => list.focus.saturating_sub(1),
                        40 => (list.focus + 1).min(list.count - 1),
                        36 => 0,
                        _ => list.count - 1,
                    };
                    list.reveal();
                    return true;
                }
                _ => return true,
            },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => list.row(x, y),
            WM_RBUTTONDOWN | WM_KILLFOCUS => None,
            _ => return false,
        };
        let list = self.dropdown.take().unwrap();
        if let Some(index) = choice.filter(|&i| i != list.selected) {
            if let Some(i) = list.device {
                self.monitor = None;
                self.streams = None;
                board::stop();
                KillTimer(self.h, 1);
                self.sel[i] = index;
            } else {
                self.board.page = index;
            }
        }
        true
    }
}
impl Canvas {
    pub unsafe fn chevron(&self, u: &Ui, x: i32, y: i32, w: i32) {
        if u.dropdown
            .as_ref()
            .is_some_and(|d| d.x == x && d.y == y + 50)
        {
            for i in 0..5 {
                self.rounded(x + w - 24 - i, y + 19 + i, 3, 3, ACCENT);
                self.rounded(x + w - 24 + i, y + 19 + i, 3, 3, ACCENT);
            }
        } else {
            self.label(x + w - 28, y + 16, 18, 12, MUTED, icons::DOWN);
        }
    }
    pub unsafe fn dropdown(&self, u: &Ui) {
        let Some(d) = &u.dropdown else { return };
        let (x, y, w) = (d.x, d.y, d.width);
        let height = ROW * d.rows as i32 + 12;
        self.rounded(x, y, w, height, 0x393634);
        for row in 0..d.rows {
            let i = d.first + row;
            let top = y + 6 + ROW * row as i32;
            let name = d
                .device
                .map_or_else(|| format!("Bank {}", i + 1), |k| u.dev[k][i].0.clone());
            if d.focus == i {
                self.rounded(x + 6, top, w - 12, ROW, 0x514e4b);
            }
            let c = if i == d.selected { ACCENT } else { WHITE };
            self.label(x + 16, top + 10, w - 54, 14, c, &name);
            if i == d.selected {
                let right = x + w - 34;
                for j in 0..5 {
                    self.rounded(right + j, top + 18 + j, 3, 3, c);
                }
                for j in 0..9 {
                    self.rounded(right + 4 + j, top + 22 - j, 3, 3, c);
                }
            }
        }
        if d.rows < d.count {
            let h = (height - 12) * d.rows as i32 / d.count as i32;
            self.rounded(
                x + w - 5,
                y + 6 + (height - 12 - h) * d.first as i32 / (d.count - d.rows) as i32,
                3,
                h,
                MUTED,
            );
        }
    }
}
#[test]
fn list_bounds() {
    let mut list = List {
        device: Some(1),
        x: 232,
        y: 222,
        width: 484,
        count: 12,
        rows: 8,
        first: 0,
        focus: 11,
        selected: 0,
    };
    list.reveal();
    assert_eq!(list.first, 4);
    assert_eq!(list.row(260, 547), Some(11));
    assert_eq!(list.row(260, 548), None);
    assert_eq!(list.row(230, 300), None);
    list.focus = 0;
    list.reveal();
    assert_eq!(list.first, 0);
}

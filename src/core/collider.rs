#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowCollider {
    pub id: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowCollider {
    pub fn right(&self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub fn contains_point(&self, px: f32, py: f32) -> bool {
        let ix = px.round() as i32;
        let iy = py.round() as i32;
        ix >= self.x && ix < self.right() && iy >= self.y && iy < self.bottom()
    }
}

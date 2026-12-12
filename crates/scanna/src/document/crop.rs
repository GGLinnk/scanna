/// A nonempty rectangle bounded by source pixel edges.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct PixelRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PixelRegion {
    pub fn entire([width, height]: [u32; 2]) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    pub fn from_normalized(bounds: [f32; 4], [width, height]: [u32; 2]) -> Option<Self> {
        if !bounds.iter().all(|edge| edge.is_finite()) {
            return None;
        }
        let [left, top, right, bottom] = bounds.map(|edge| edge.clamp(0.0, 1.0));
        if left >= right || top >= bottom {
            return None;
        }
        let edge = |value: f32, extent| (f64::from(value) * f64::from(extent)).round() as u32;
        let x = edge(left, width).min(width - 1);
        let y = edge(top, height).min(height - 1);
        Some(Self {
            x,
            y,
            width: edge(right, width).max(x + 1) - x,
            height: edge(bottom, height).max(y + 1) - y,
        })
    }

    pub fn normalized(self, [width, height]: [u32; 2]) -> [f32; 4] {
        [
            self.x as f32 / width as f32,
            self.y as f32 / height as f32,
            (self.x + self.width) as f32 / width as f32,
            (self.y + self.height) as f32 / height as f32,
        ]
    }

    pub fn rotated(mut self, mut dimensions: [u32; 2], turns: u8) -> Self {
        for _ in 0..turns {
            self = Self {
                x: dimensions[1] - self.y - self.height,
                y: self.x,
                width: self.height,
                height: self.width,
            };
            dimensions.swap(0, 1);
        }
        self
    }

    pub fn scaled(self, source: [u32; 2], target: [u32; 2]) -> Self {
        let edge = |value, axis: usize| {
            let numerator = u64::from(value) * u64::from(target[axis]);
            let denominator = u64::from(source[axis]);
            ((numerator + denominator / 2) / denominator) as u32
        };
        let x = edge(self.x, 0).min(target[0] - 1);
        let y = edge(self.y, 1).min(target[1] - 1);
        Self {
            x,
            y,
            width: edge(self.x + self.width, 0).max(x + 1) - x,
            height: edge(self.y + self.height, 1).max(y + 1) - y,
        }
    }
}

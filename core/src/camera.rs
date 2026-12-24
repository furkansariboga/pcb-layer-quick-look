//! The math behind zoom and move, without a window, so that it can be tested.
//! Screen coordinates are in points from the center of the view, with y up.

const MARGIN: f64 = 1.12;
/// The closest look, in points per millimeter: a point is a quarter micrometer.
const CLOSEST: f64 = 4000.0;
/// The view from farthest away, compared with the whole layer.
const FARTHEST: f64 = 0.1;

pub struct Camera {
    size: [f64; 2],
    /// Millimeters from the center of the layer.
    target: [f64; 2],
    points_per_mm: f64,
    width: f64,
    height: f64,
    /// Keep fitting when the view changes its size.
    fitted: bool,
    /// What texts and buttons cover at the edges: left, top, bottom.
    covered: [f64; 3],
}

impl Default for Camera {
    fn default() -> Self {
        Camera { size: [1.0; 2], target: [0.0; 2], points_per_mm: 1.0, width: 1.0, height: 1.0, fitted: true, covered: [0.0; 3] }
    }
}

impl Camera {
    pub fn set_size(&mut self, size: [f64; 2]) {
        let least = size[0].max(size[1]).max(1e-3) * 1e-3;
        self.size = size.map(|s| if s.is_finite() { s.max(least) } else { 1.0 });
        self.fit();
    }
    pub fn set_viewport(&mut self, width: f64, height: f64, covered: [f64; 3]) {
        let [left, top, bottom] = covered;
        let useful = left < width * 0.6 && top + bottom < height * 0.6;
        self.covered = if useful { covered.map(|c| c.max(0.0)) } else { [0.0; 3] };
        if width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite() {
            self.width = width;
            self.height = height;
            if self.fitted {
                self.fit();
            }
        }
    }
    fn fitted_scale(&self) -> f64 {
        let [left, top, bottom] = self.covered;
        ((self.width - left) / self.size[0]).min((self.height - top - bottom) / self.size[1]) / MARGIN
    }
    pub fn fit(&mut self) {
        self.points_per_mm = self.fitted_scale();
        let [left, top, bottom] = self.covered;
        self.target = [-left / 2.0 / self.points_per_mm, (top - bottom) / 2.0 / self.points_per_mm];
        self.fitted = true;
    }
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.target = [self.target[0] - dx / self.points_per_mm, self.target[1] - dy / self.points_per_mm];
            self.clamp();
            self.fitted = false;
        }
    }
    /// A factor above 1 enlarges. The point under (x, y) stays where it is.
    pub fn zoom(&mut self, factor: f64, x: f64, y: f64) {
        if !(factor > 0.0 && factor.is_finite() && x.is_finite() && y.is_finite()) {
            return;
        }
        let under = self.under(x, y);
        let fitted = self.fitted_scale();
        self.points_per_mm = (self.points_per_mm * factor).clamp(fitted * FARTHEST, CLOSEST.max(fitted * 4.0));
        self.target = [under[0] - x / self.points_per_mm, under[1] - y / self.points_per_mm];
        self.clamp();
        self.fitted = false;
    }
    /// The layer can't get lost: a part of its surroundings stays in view.
    fn clamp(&mut self) {
        for (k, view) in [self.width, self.height].into_iter().enumerate() {
            let limit = self.size[k] / 2.0 + view / 2.0 / self.points_per_mm * 0.8;
            self.target[k] = self.target[k].clamp(-limit, limit);
        }
    }
    /// What is at a place on screen, in millimeters from the center of the layer.
    pub fn under(&self, x: f64, y: f64) -> [f64; 2] {
        [self.target[0] + x / self.points_per_mm, self.target[1] + y / self.points_per_mm]
    }
    pub fn target(&self) -> [f64; 2] {
        self.target
    }
    pub fn points_per_mm(&self) -> f64 {
        self.points_per_mm
    }
    /// 1 when the layer fits.
    pub fn magnification(&self) -> f64 {
        self.points_per_mm / self.fitted_scale()
    }
}

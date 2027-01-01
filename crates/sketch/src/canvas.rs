//! Draws triangles into a picture with the processor alone.

pub type V = [f32; 3];
pub type Colour = [f32; 3];

pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn by(a: V, s: f32) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn unit(a: V) -> V {
    by(a, 1.0 / dot(a, a).sqrt().max(1e-9))
}
/// Turns a place by x y z w, the way turns travel in the messages.
pub fn turned(q: [f32; 4], p: V) -> V {
    let v = [q[0], q[1], q[2]];
    add(p, by(cross(v, add(cross(v, p), by(p, q[3]))), 2.0))
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub eye: V,
    pub at: V,
    /// How much is seen from top to bottom, in degrees.
    pub wide: f32,
}

const NEAR: f32 = 0.05;
const SUN: V = [0.35, 0.8, 0.48];

pub struct Canvas {
    wide: usize,
    high: usize,
    dots: Vec<Colour>,
    /// One divided by how far away the thing in each dot is.
    close: Vec<f32>,
    eye: V,
    axes: [V; 3],
    zoom: f32,
    /// How many dots something other than the ground has been drawn on.
    pub drawn: usize,
}

impl Canvas {
    pub fn new(wide: usize, high: usize, c: Camera) -> Canvas {
        let ahead = unit(sub(c.at, c.eye));
        let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
        let sky = |y: usize| {
            let t = y as f32 / high as f32;
            [0.55 + 0.25 * t, 0.68 + 0.17 * t, 0.80 + 0.07 * t]
        };
        Canvas {
            wide, high, dots: (0..wide * high).map(|i| sky(i / wide)).collect(), close: vec![0.0; wide * high],
            eye: c.eye, axes: [right, cross(right, ahead), ahead],
            zoom: high as f32 / 2.0 / (c.wide.to_radians() / 2.0).tan(), drawn: 0,
        }
    }

    /// `solid` below 1 lets what is behind shine through; draw such things last.
    pub fn triangle(&mut self, corners: [V; 3], colour: Colour, solid: f32) {
        let n = unit(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
        // Lit from both sides, so it does not matter which side is the front.
        let n = if dot(n, sub(self.eye, corners[0])) < 0.0 { by(n, -1.0) } else { n };
        let light = 0.45 + 0.6 * dot(n, unit(SUN)).max(0.0) + 0.1 * n[1];
        self.flat(corners, by(colour, light), solid);
    }

    /// The same without light and shade.
    pub fn flat(&mut self, corners: [V; 3], colour: Colour, solid: f32) {
        let seen = corners.map(|p| {
            let d = sub(p, self.eye);
            self.axes.map(|a| dot(a, d))
        });
        // What is behind the eye is cut off.
        let mut kept: Vec<V> = Vec::with_capacity(4);
        for i in 0..3 {
            let (a, b) = (seen[i], seen[(i + 1) % 3]);
            if a[2] >= NEAR {
                kept.push(a);
            }
            if (a[2] >= NEAR) != (b[2] >= NEAR) {
                kept.push(add(a, by(sub(b, a), (NEAR - a[2]) / (b[2] - a[2]))));
            }
        }
        let on: Vec<V> = kept.iter().map(|p| {
            [self.wide as f32 / 2.0 + p[0] / p[2] * self.zoom, self.high as f32 / 2.0 - p[1] / p[2] * self.zoom, 1.0 / p[2]]
        }).collect();
        for i in 2..on.len() {
            self.fill([on[0], on[i - 1], on[i]], colour, solid);
        }
    }

    fn fill(&mut self, [a, b, c]: [V; 3], colour: Colour, solid: f32) {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if !area.is_finite() || area.abs() < 1e-6 {
            return;
        }
        let range = |k: usize, most: usize| {
            let (low, high) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            (low - 0.5).ceil().clamp(0.0, most as f32) as usize..(high - 0.5).floor().clamp(-1.0, most as f32 - 1.0) as isize as usize + 1
        };
        if a[0].max(b[0]).max(c[0]) < 0.5 || a[1].max(b[1]).max(c[1]) < 0.5 {
            return;
        }
        for y in range(1, self.high) {
            for x in range(0, self.wide) {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let side = |a: V, b: V| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
                let (u, v, w) = (side(b, c), side(c, a), side(a, b));
                let i = y * self.wide + x;
                let close = u * a[2] + v * b[2] + w * c[2];
                if u < 0.0 || v < 0.0 || w < 0.0 || close <= self.close[i] {
                    continue;
                }
                if solid >= 1.0 {
                    self.close[i] = close;
                }
                self.dots[i] = add(by(self.dots[i], 1.0 - solid), by(colour, solid));
                self.drawn += 1;
            }
        }
    }

    /// Four corners in a ring.
    pub fn quad(&mut self, p: [V; 4], colour: Colour, solid: f32) {
        self.triangle([p[0], p[1], p[2]], colour, solid);
        self.triangle([p[0], p[2], p[3]], colour, solid);
    }

    /// A box around a place, with three half sides.
    pub fn block(&mut self, at: V, half: [V; 3], colour: Colour) {
        for k in 0..3 {
            let (out, u, v) = (half[k], half[(k + 1) % 3], half[(k + 2) % 3]);
            for way in [1.0, -1.0] {
                let m = add(at, by(out, way));
                let corner = |a: f32, b: f32| add(m, add(by(u, a), by(v, b)));
                self.quad([corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], colour, 1.0);
            }
        }
    }

    /// A glowing dot that always faces the eye.
    pub fn spot(&mut self, at: V, size: f32, colour: Colour, solid: f32) {
        let ring = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / 10.0;
            add(at, add(by(self.axes[0], a.cos() * size), by(self.axes[1], a.sin() * size)))
        };
        let ring: Vec<V> = (0..10).map(ring).collect();
        for i in 0..10 {
            self.flat([at, ring[i], ring[(i + 1) % 10]], colour, solid);
        }
    }

    /// A line of some thickness that always faces the eye.
    pub fn line(&mut self, a: V, b: V, thick: f32, colour: Colour) {
        let out = by(unit(cross(sub(b, a), sub(self.eye, a))), thick / 2.0);
        let p = [sub(a, out), sub(b, out), add(b, out), add(a, out)];
        self.flat([p[0], p[1], p[2]], colour, 1.0);
        self.flat([p[0], p[2], p[3]], colour, 1.0);
    }

    /// Flat ground around a place, in squares so that depth can be seen.
    pub fn ground(&mut self, middle: V, colour: Colour) {
        self.grounds(middle, 5.0, |_, _| colour);
    }

    /// The same with a colour for each place.
    pub fn grounds(&mut self, middle: V, size: f32, colour: impl Fn(f32, f32) -> Colour) {
        let before = self.drawn;
        let far = (60.0 / size) as i32;
        for i in -far..far {
            for j in -far..far {
                let c = [(middle[0] / size).round() * size + i as f32 * size, 0.0, (middle[2] / size).round() * size + j as f32 * size];
                let p = [c, add(c, [size, 0.0, 0.0]), add(c, [size, 0.0, size]), add(c, [0.0, 0.0, size])].map(|p| [p[0], -0.01, p[2]]);
                let even = (c[0] / size + c[2] / size).round() as i64 % 2 == 0;
                self.quad(p, by(colour(c[0] + size * 0.5, c[2] + size * 0.5), if even { 1.0 } else { 0.94 }), 1.0);
            }
        }
        self.drawn = before;
    }

    /// The picture as a PNG file, not made smaller, so no library is needed.
    pub fn png(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity((self.wide * 3 + 1) * self.high);
        for row in self.dots.chunks(self.wide) {
            raw.push(0);
            raw.extend(row.iter().flatten().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
        let mut packed = vec![0x78, 0x01];
        let blocks = raw.chunks(65535);
        let last = blocks.len() - 1;
        for (i, b) in blocks.enumerate() {
            packed.push((i == last) as u8);
            packed.extend((b.len() as u16).to_le_bytes());
            packed.extend((!(b.len() as u16)).to_le_bytes());
            packed.extend(b);
        }
        let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| ((a + *v as u32) % 65521, (b + a + *v as u32) % 65521));
        packed.extend((b << 16 | a).to_be_bytes());
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut head = vec![];
        head.extend((self.wide as u32).to_be_bytes());
        head.extend((self.high as u32).to_be_bytes());
        head.extend([8, 2, 0, 0, 0]);
        for (name, data) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &vec![])] {
            file.extend((data.len() as u32).to_be_bytes());
            let from = file.len();
            file.extend(name);
            file.extend(data);
            let sum = !file[from..].iter().fold(!0u32, |mut c, b| {
                c ^= *b as u32;
                (0..8).for_each(|_| c = if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 });
                c
            });
            file.extend(sum.to_be_bytes());
        }
        file
    }
}

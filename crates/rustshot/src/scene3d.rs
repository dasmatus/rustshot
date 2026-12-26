use crate::color::{Color, LinearRgb};
use crate::error::{Error, Result};
use crate::frame::Frame;
use crate::math::{Mat4, Transform, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn cube() -> Self {
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            (
                [0.0, 0.0, 1.0],
                [
                    [-1.0, -1.0, 1.0],
                    [1.0, -1.0, 1.0],
                    [1.0, 1.0, 1.0],
                    [-1.0, 1.0, 1.0],
                ],
            ),
            (
                [0.0, 0.0, -1.0],
                [
                    [1.0, -1.0, -1.0],
                    [-1.0, -1.0, -1.0],
                    [-1.0, 1.0, -1.0],
                    [1.0, 1.0, -1.0],
                ],
            ),
            (
                [0.0, 1.0, 0.0],
                [
                    [-1.0, 1.0, 1.0],
                    [1.0, 1.0, 1.0],
                    [1.0, 1.0, -1.0],
                    [-1.0, 1.0, -1.0],
                ],
            ),
            (
                [0.0, -1.0, 0.0],
                [
                    [-1.0, -1.0, -1.0],
                    [1.0, -1.0, -1.0],
                    [1.0, -1.0, 1.0],
                    [-1.0, -1.0, 1.0],
                ],
            ),
            (
                [1.0, 0.0, 0.0],
                [
                    [1.0, -1.0, 1.0],
                    [1.0, -1.0, -1.0],
                    [1.0, 1.0, -1.0],
                    [1.0, 1.0, 1.0],
                ],
            ),
            (
                [-1.0, 0.0, 0.0],
                [
                    [-1.0, -1.0, -1.0],
                    [-1.0, -1.0, 1.0],
                    [-1.0, 1.0, 1.0],
                    [-1.0, 1.0, -1.0],
                ],
            ),
        ];
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        faces.iter().for_each(|(normal, corners)| {
            let base = vertices.len() as u32;
            corners.iter().for_each(|p| {
                vertices.push(Vertex {
                    position: Vec3::new(p[0], p[1], p[2]),
                    normal: Vec3::new(normal[0], normal[1], normal[2]),
                });
            });
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        });
        Self { vertices, indices }
    }

    pub fn octahedron() -> Self {
        let pts = [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, -1.0),
        ];
        let faces = [
            [4, 0, 2],
            [4, 2, 1],
            [4, 1, 3],
            [4, 3, 0],
            [5, 2, 0],
            [5, 1, 2],
            [5, 3, 1],
            [5, 0, 3],
        ];
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        faces.iter().for_each(|face| {
            let a = pts[face[0]];
            let b = pts[face[1]];
            let c = pts[face[2]];
            let normal = b.minus(a).cross(c.minus(a)).normalize();
            let base = vertices.len() as u32;
            [a, b, c].iter().for_each(|p| {
                vertices.push(Vertex {
                    position: *p,
                    normal,
                });
            });
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        });
        Self { vertices, indices }
    }

    pub fn sphere(stacks: u32, slices: u32) -> Result<Self> {
        if stacks < 2 || slices < 3 {
            return Err(Error::render("sphere needs stacks >= 2 and slices >= 3"));
        }
        let mut vertices = Vec::new();
        (0..=stacks).for_each(|i| {
            let v = i as f32 / stacks as f32;
            let phi = v * std::f32::consts::PI;
            (0..=slices).for_each(|j| {
                let u = j as f32 / slices as f32;
                let theta = u * std::f32::consts::TAU;
                let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                vertices.push(Vertex {
                    position: n,
                    normal: n,
                });
            });
        });
        let stride = slices + 1;
        let mut indices = Vec::new();
        (0..stacks).for_each(|i| {
            (0..slices).for_each(|j| {
                let a = i * stride + j;
                let b = a + stride;
                indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            });
        });
        Ok(Self { vertices, indices })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub albedo: Color,
    pub ambient: f32,
    pub diffuse: f32,
}

impl Material {
    pub fn matte(albedo: Color) -> Self {
        Self {
            albedo,
            ambient: 0.18,
            diffuse: 0.82,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y_deg: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Vec3::new(0.0, 0.6, 3.4),
            target: Vec3::ZERO,
            up: Vec3::UP,
            fov_y_deg: 40.0,
            near: 0.1,
            far: 40.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub direction: Vec3,
    pub color: LinearRgb,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            direction: Vec3::new(-0.4, -0.8, -0.5).normalize(),
            color: LinearRgb {
                r: 1.0,
                g: 0.96,
                b: 0.9,
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Instance {
    pub mesh: Mesh,
    pub transform: Transform,
    pub material: Material,
}

/// CPU 3D world rendered with a deterministic z-buffer.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub camera: Camera,
    pub light: Light,
    pub instances: Vec<Instance>,
}

impl World {
    pub fn new() -> Self {
        Self {
            camera: Camera::default(),
            light: Light::default(),
            instances: Vec::new(),
        }
    }

    pub fn push(&mut self, instance: Instance) {
        self.instances.push(instance);
    }

    pub fn render(&self, frame: &mut Frame) -> Result<()> {
        let width = frame.width();
        let height = frame.height();
        let mut depth = vec![f32::INFINITY; (width * height) as usize];
        let aspect = width as f32 / height as f32;
        let view = Mat4::look_at(self.camera.eye, self.camera.target, self.camera.up);
        let proj = Mat4::perspective(
            self.camera.fov_y_deg.to_radians(),
            aspect,
            self.camera.near,
            self.camera.far,
        );
        let view_proj = proj.multiply(view);

        self.instances.iter().try_for_each(|instance| {
            raster_instance(frame, &mut depth, instance, view_proj, self.light)
        })
    }
}

fn raster_instance(
    frame: &mut Frame,
    depth: &mut [f32],
    instance: &Instance,
    view_proj: Mat4,
    light: Light,
) -> Result<()> {
    let model = instance.transform.matrix();
    let mvp = view_proj.multiply(model);
    let width = frame.width() as i32;
    let height = frame.height() as i32;
    let albedo = LinearRgb::from_srgb(instance.material.albedo);

    instance.indices_triangles().try_for_each(|tri| {
        let vertex = |idx: u32| {
            instance
                .mesh
                .vertices
                .get(idx as usize)
                .copied()
                .ok_or_else(|| Error::render("mesh index out of range"))
        };
        let a = vertex(tri[0])?;
        let b = vertex(tri[1])?;
        let c = vertex(tri[2])?;
        let pa = project(mvp, model, a, width, height);
        let pb = project(mvp, model, b, width, height);
        let pc = project(mvp, model, c, width, height);
        fill_triangle(
            frame,
            depth,
            TriangleShade {
                a: pa,
                b: pb,
                c: pc,
                albedo,
                material: instance.material,
                light,
            },
        );
        Ok(())
    })
}

impl Instance {
    fn indices_triangles(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2]])
    }
}

#[derive(Clone, Copy)]
struct ScreenVert {
    x: f32,
    y: f32,
    z: f32,
    normal: Vec3,
}

fn project(mvp: Mat4, model: Mat4, vertex: Vertex, width: i32, height: i32) -> ScreenVert {
    let clip = mvp.transform_point(vertex.position);
    let ndc_x = clip.x;
    let ndc_y = clip.y;
    ScreenVert {
        x: (ndc_x * 0.5 + 0.5) * width as f32,
        y: (1.0 - (ndc_y * 0.5 + 0.5)) * height as f32,
        z: clip.z,
        normal: model.transform_vector(vertex.normal).normalize(),
    }
}

struct TriangleShade {
    a: ScreenVert,
    b: ScreenVert,
    c: ScreenVert,
    albedo: LinearRgb,
    material: Material,
    light: Light,
}

fn fill_triangle(frame: &mut Frame, depth: &mut [f32], tri: TriangleShade) {
    let TriangleShade {
        a,
        b,
        c,
        albedo,
        material,
        light,
    } = tri;
    let area = edge(a, b, c.x, c.y);
    if area.abs() <= 1.0e-5 {
        return;
    }
    // Back-face cull in screen space (y down flips winding).
    if area > 0.0 {
        return;
    }
    let min_x = a.x.min(b.x).min(c.x).floor().max(0.0) as i32;
    let max_x = a.x.max(b.x).max(c.x).ceil().min(frame.width() as f32 - 1.0) as i32;
    let min_y = a.y.min(b.y).min(c.y).floor().max(0.0) as i32;
    let max_y =
        a.y.max(b.y)
            .max(c.y)
            .ceil()
            .min(frame.height() as f32 - 1.0) as i32;
    let width = frame.width();

    (min_y..=max_y).for_each(|y| {
        (min_x..=max_x).for_each(|x| {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let w0 = edge(b, c, px, py);
            let w1 = edge(c, a, px, py);
            let w2 = edge(a, b, px, py);
            if w0 > 0.0 || w1 > 0.0 || w2 > 0.0 {
                return;
            }
            let inv = 1.0 / area;
            let b0 = w0 * inv;
            let b1 = w1 * inv;
            let b2 = w2 * inv;
            let z = a.z * b0 + b.z * b1 + c.z * b2;
            let idx = (y as u32 * width + x as u32) as usize;
            if z >= depth[idx] {
                return;
            }
            depth[idx] = z;
            let normal = Vec3::new(
                a.normal.x * b0 + b.normal.x * b1 + c.normal.x * b2,
                a.normal.y * b0 + b.normal.y * b1 + c.normal.y * b2,
                a.normal.z * b0 + b.normal.z * b1 + c.normal.z * b2,
            )
            .normalize();
            let ndotl = (-normal.dot(light.direction)).max(0.0);
            let lit = albedo
                .scale(material.ambient)
                .plus(albedo.scale(material.diffuse * ndotl));
            let lit = LinearRgb {
                r: lit.r * light.color.r,
                g: lit.g * light.color.g,
                b: lit.b * light.color.b,
            };
            frame.set(x, y, lit.to_srgb(255));
        });
    });
}

fn edge(a: ScreenVert, b: ScreenVert, x: f32, y: f32) -> f32 {
    (x - a.x) * (b.y - a.y) - (y - a.y) * (b.x - a.x)
}

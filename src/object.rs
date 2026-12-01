use crate::mathutils::dot;
use glam::{Mat4, Vec4};
use vulkano::{buffer::BufferContents, pipeline::graphics::vertex_input::Vertex};

#[derive(BufferContents, Vertex, Clone, Copy)]
#[repr(C)]
pub struct TriangleVertex {
    #[format(R32G32B32_SFLOAT)]
    position: [f32; 3],
    #[format(R32G32_SFLOAT)]
    aTexCoord: [f32; 2],
}

impl From<([f32; 3], [f32; 2])> for TriangleVertex {
    fn from(value: ([f32; 3], [f32; 2])) -> Self {
        let (position, aTexCoord) = value;
        TriangleVertex {
            position,
            aTexCoord,
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Copy, BufferContents)]
#[repr(C)]
pub struct Triangle {
    verts: [TriangleVertex; 3],
}

impl Triangle {
    fn new(verts: [([f32; 3], [f32; 2]); 3]) -> Self {
        Triangle {
            verts: verts.map(TriangleVertex::from),
        }
    }
}

impl From<[([f32; 3], [f32; 2]); 3]> for Triangle {
    fn from(verts: [([f32; 3], [f32; 2]); 3]) -> Self {
        Triangle {
            verts: verts.map(TriangleVertex::from),
        }
    }
}

impl Into<[TriangleVertex; 3]> for Triangle {
    fn into(self) -> [TriangleVertex; 3] {
        self.verts
    }
}

pub struct Object {
    pos: [f32; 3],
    mesh: Vec<Triangle>,
}

impl Object {
    pub fn new(pos: [f32; 3], mesh: Vec<[([f32; 3], [f32; 2]); 3]>) -> Self {
        Object {
            pos,
            mesh: mesh.iter().map(|t| Triangle::from(*t)).collect(),
        }
    }

    pub fn mesh(self) -> Vec<TriangleVertex> {
        self.mesh.iter().map(|&t| t.verts).flatten().collect()
    }

    pub fn orbit_x(&mut self, dt: f32, omega: f32) {
        let theta = dt * omega;
        let rot_mat = [
            [1.0, 0.0, 0.0],
            [0.0, f32::cos(theta), -f32::sin(theta)],
            [0.0, f32::sin(theta), f32::cos(theta)],
        ];
        self.pos = [
            dot(rot_mat[0], self.pos),
            dot(rot_mat[1], self.pos),
            dot(rot_mat[2], self.pos),
        ];
    }

    pub fn model(&self) -> Mat4 {
        Mat4 {
            x_axis: Vec4::new(1., 0., 0., 0.),
            y_axis: Vec4::new(0., 1., 0., 0.),
            z_axis: Vec4::new(0., 0., 1., 0.),
            w_axis: Vec4::new(self.pos[0], self.pos[1], self.pos[2], 1.),
        }
    }
}

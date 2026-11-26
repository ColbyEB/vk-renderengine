use glam::{Mat4, Vec4};
use vulkano::{buffer::BufferContents, pipeline::graphics::vertex_input::Vertex};

#[derive(BufferContents, Vertex, Clone, Copy)]
#[repr(C)]
pub struct TriangleVertex {
    #[format(R32G32B32_SFLOAT)]
    position: [f32; 3],
}

impl From<[f32; 3]> for TriangleVertex {
    fn from(value: [f32; 3]) -> Self {
        TriangleVertex { position: value }
    }
}
#[allow(dead_code)]
#[derive(Clone, Copy, BufferContents)]
#[repr(C)]
pub struct Triangle {
    verts: [TriangleVertex; 3],
}

impl Triangle {
    fn new(verts: [[f32; 3]; 3]) -> Self {
        Triangle {
            verts: verts.map(TriangleVertex::from),
        }
    }
}

impl From<[[f32; 3]; 3]> for Triangle {
    fn from(verts: [[f32; 3]; 3]) -> Self {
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
    pub fn new(pos: [f32; 3], mesh: Vec<[[f32; 3]; 3]>) -> Self {
        Object {
            pos,
            mesh: mesh.iter().map(|t| Triangle::from(*t)).collect(),
        }
    }
    //pub fn mesh(self) -> Vec<[[f32; 3]; 3]> {
    //    self.mesh.iter().map(|&t| t.into()).collect()
    //}

    pub fn mesh(self) -> Vec<Triangle> {
        self.mesh
    }

    pub fn model(&self) -> Mat4 {
        Mat4 {
            x_axis: Vec4::new(1., 0., 0., self.pos[0]),
            y_axis: Vec4::new(0., 1., 0., self.pos[1]),
            z_axis: Vec4::new(0., 0., 1., self.pos[2]),
            w_axis: Vec4::new(0., 0., 0., 1.),
        }
    }
}

//#[repr(C)]
//#[derive(BufferContents, Clone, Copy)]
//pub struct Mat4 {
//    mat: [[f32; 4]; 4],
//}

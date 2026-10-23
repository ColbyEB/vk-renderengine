extern crate ash;
use std::convert::TryInto;
use std::env;
use std::fs::File;
use std::fs::{read, read_dir, DirEntry};
use std::io::{self, Read};
use std::ops::Deref;
use std::path::Path;
use std::path::PathBuf;

pub enum ShaderType {
    Frag,
    Vert,
}

impl ShaderType {
    fn to_str(&self) -> String {
        match self {
            ShaderType::Frag => String::from("frag.spv"),
            ShaderType::Vert => String::from("vert.spv"),
        }
    }
}

pub fn load_shaders(t: ShaderType) -> Vec<u32> {
    let mut exe_path = env::current_exe().expect("Failed to get current exe path");

    exe_path.pop();
    exe_path.pop();
    exe_path.pop();

    exe_path.push("shaders");
    let directory = read_dir(&exe_path).expect("shaders directory missing");

    let name = t.to_str();

    let files: Vec<PathBuf> = directory
        .filter_map(|entry| entry.ok()) // Ignore broken directory entries
        .map(|entry| entry.path())
        .filter(|path| path.ends_with(&name))
        .collect();

    let filepath = files
        .get(0)
        .expect(format!("no shaders of type {} found", name).as_str())
        .as_path();
    let mut file = File::open(filepath).expect("io error");
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).expect("io error2");

    bytes
        .chunks_exact(4)
        .map(|chunk| {
            let array: [u8; 4] = chunk.try_into().expect("slice size mismatch");
            u32::from_ne_bytes(array)
        })
        .collect()
}

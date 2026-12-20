use super::Pose;
use super::geometry::Vertex;
use raylib_sys as rl;
use rl::rlShaderUniformDataType::{RL_SHADER_UNIFORM_INT, RL_SHADER_UNIFORM_VEC4};
use std::ffi::CString;
use std::path::Path;

pub(super) struct Material(pub rl::Texture2D);

impl Material {
    pub fn load(path: &Path) -> Self {
        let file =
            CString::new(path.as_os_str().as_encoded_bytes()).expect("invalid resource path");
        unsafe {
            let mut texture = rl::LoadTexture(file.as_ptr());
            assert_ne!(texture.id, 0, "missing exhibit material {}", path.display());
            rl::GenTextureMipmaps(&mut texture);
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
            rl::SetTextureWrap(texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            Self(texture)
        }
    }
}

impl Drop for Material {
    fn drop(&mut self) {
        unsafe { rl::UnloadTexture(self.0) }
    }
}

pub(super) struct Mesh {
    vao: u32,
    vbo: u32,
    count: i32,
}

impl Mesh {
    pub fn upload(vertices: &[Vertex]) -> Self {
        let stride = size_of::<Vertex>() as i32;
        unsafe {
            let vao = rl::rlLoadVertexArray();
            assert!(
                vao != 0 && rl::rlEnableVertexArray(vao),
                "exhibits require OpenGL 3.3 or GLES 3"
            );
            let vbo = rl::rlLoadVertexBuffer(
                vertices.as_ptr().cast(),
                size_of_val(vertices) as i32,
                false,
            );
            for (slot, size, offset) in [(0, 3, 0), (1, 3, 12), (2, 2, 24), (3, 4, 32)] {
                rl::rlSetVertexAttribute(slot, size, rl::RL_FLOAT as i32, false, stride, offset);
                rl::rlEnableVertexAttribute(slot);
            }
            rl::rlDisableVertexArray();
            rl::rlDisableVertexBuffer();
            Self {
                vao,
                vbo,
                count: vertices.len() as i32,
            }
        }
    }

    fn draw(&self) {
        unsafe {
            rl::rlEnableVertexArray(self.vao);
            rl::rlDrawVertexArray(0, self.count);
        }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadVertexArray(self.vao);
            rl::rlUnloadVertexBuffer(self.vbo);
        }
    }
}

pub(super) struct Program {
    id: u32,
    rotation: i32,
    screen: i32,
    pose: i32,
    plastic: i32,
    ambient: i32,
}

// A brief foil sweep on selection and occasionally afterwards. Leave all
// of the miniature still for the first two seconds and when motion is off.
fn ambient(seconds: f32) -> [f32; 4] {
    if seconds <= 0. {
        return [0.; 4];
    }
    let idle = (seconds - 2.).max(0.);
    let sweep = ((seconds % 9.5) - 0.25) / 2.2;
    [
        2.5 * sweep - 0.82,
        (idle * 0.48).sin(),
        (idle * 1.35).sin(),
        (sweep.min(1. - sweep) * 9.).clamp(0., 1.),
    ]
}

impl Program {
    pub fn new() -> Self {
        unsafe {
            let es = rl::rlGetVersion() >= rl::rlGlVersion::RL_OPENGL_ES_20 as i32;
            let source = |stage: &str, precision: &str| {
                let header = if es {
                    format!("#version 300 es\nprecision {precision} float;\n")
                } else {
                    "#version 330\n".to_string()
                };
                CString::new(header + stage).unwrap()
            };
            let vert = source(include_str!("material.vert"), "highp");
            let frag = source(include_str!("material.frag"), "mediump");
            let id = rl::rlLoadShaderProgram(vert.as_ptr(), frag.as_ptr());
            assert!(
                id != 0 && id != rl::rlGetShaderIdDefault(),
                "exhibit shader failed to link"
            );
            let location = |name: &std::ffi::CStr| rl::rlGetLocationUniform(id, name.as_ptr());
            rl::rlEnableShader(id);
            for (slot, sampler) in [(0i32, c"atlas"), (1, c"artwork"), (2, c"lettering")] {
                rl::rlSetUniform(
                    location(sampler),
                    (&raw const slot).cast(),
                    RL_SHADER_UNIFORM_INT as i32,
                    1,
                );
            }
            rl::rlDisableShader();
            Self {
                id,
                rotation: location(c"rotation"),
                screen: location(c"screen"),
                pose: location(c"pose"),
                plastic: location(c"plastic"),
                ambient: location(c"ambient"),
            }
        }
    }

    pub fn draw(&self, pose: Pose, dye: [f32; 4], textures: [u32; 3], shell: &Mesh, print: &Mesh) {
        // Finish any earlier UI in raylib's batch. Work in its existing
        // projection so HiDPI, render textures and scissors use the same space.
        unsafe {
            rl::rlDrawRenderBatchActive();
            let screen =
                rl::MatrixMultiply(rl::rlGetMatrixModelview(), rl::rlGetMatrixProjection());
            let rotation = rl::MatrixMultiply(
                rl::MatrixMultiply(rl::MatrixRotateY(pose.yaw), rl::MatrixRotateX(pose.pitch)),
                rl::MatrixRotateZ(pose.roll),
            );
            let frame = [pose.x, pose.y, pose.width, pose.light.clamp(0., 1.)];
            rl::rlEnableShader(self.id);
            rl::rlSetUniformMatrix(self.screen, screen);
            rl::rlSetUniformMatrix(self.rotation, rotation);
            for (loc, values) in [
                (self.pose, frame),
                (self.plastic, dye),
                (self.ambient, ambient(pose.ambient)),
            ] {
                rl::rlSetUniform(
                    loc,
                    values.as_ptr().cast(),
                    RL_SHADER_UNIFORM_VEC4 as i32,
                    1,
                );
            }
            for (slot, id) in textures.into_iter().enumerate() {
                rl::rlActiveTextureSlot(slot as i32);
                rl::rlEnableTexture(id);
            }
            rl::rlEnableDepthTest();
            rl::rlDisableColorBlend();
            shell.draw();
            rl::rlEnableColorBlend();
            rl::rlDisableDepthMask();
            print.draw();
            rl::rlEnableDepthMask();
            rl::rlDisableDepthTest();
            rl::rlDisableVertexArray();
            for slot in (0..3).rev() {
                rl::rlActiveTextureSlot(slot);
                rl::rlDisableTexture();
            }
            rl::rlDisableShader();
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        unsafe { rl::rlUnloadShaderProgram(self.id) }
    }
}

#[cfg(test)]
mod tests {
    use super::ambient;

    #[test]
    fn still_mode_and_idle_have_independent_motion() {
        assert_eq!(ambient(0.), [0.; 4]);
        let entry = ambient(1.);
        assert_eq!(&entry[1..3], &[0., 0.]);
        assert_eq!(entry[3], 1.);
        let idle = ambient(4.);
        assert!(idle[1] > 0. && idle[2] > 0.);
        assert_eq!(idle[3], 0.);
    }
}

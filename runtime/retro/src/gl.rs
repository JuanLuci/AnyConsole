// SPDX-License-Identifier: MPL-2.0
//! The slice of OpenGL / OpenGL ES 3 the adapter uses for hardware rendering,
//! shared by Windows (WGL) and Android (EGL).
//!
//! Nothing here is linked: the functions come from a loader (wglGetProcAddress,
//! eglGetProcAddress) passed to [`Gl::load`], so the same code serves both.
//! The FBO ([`Fbo`]) is where the core draws: an RGBA8 texture (Android draws
//! it onto the screen) plus depth/stencil if the core asked for it.

#![allow(clippy::upper_case_acronyms)]

use core::ffi::{CStr, c_char, c_void};

pub type GLenum = u32;
pub type GLuint = u32;
pub type GLint = i32;
pub type GLsizei = i32;
pub type GLfloat = f32;
pub type GLboolean = u8;
pub type GLbitfield = u32;

pub const NO_ERROR: GLenum = 0;
pub const VENDOR: GLenum = 0x1F00;
pub const RENDERER: GLenum = 0x1F01;
pub const VERSION: GLenum = 0x1F02;

pub const FRAMEBUFFER: GLenum = 0x8D40;
pub const READ_FRAMEBUFFER: GLenum = 0x8CA8;
pub const DRAW_FRAMEBUFFER: GLenum = 0x8CA9;
pub const READ_FRAMEBUFFER_BINDING: GLenum = 0x8CAA;
pub const FRAMEBUFFER_COMPLETE: GLenum = 0x8CD5;
pub const RENDERBUFFER: GLenum = 0x8D41;
pub const COLOR_ATTACHMENT0: GLenum = 0x8CE0;
pub const DEPTH_ATTACHMENT: GLenum = 0x8D00;
pub const DEPTH_STENCIL_ATTACHMENT: GLenum = 0x821A;
pub const DEPTH24_STENCIL8: GLenum = 0x88F0;
pub const DEPTH_COMPONENT24: GLenum = 0x81A6;

pub const TEXTURE_2D: GLenum = 0x0DE1;
pub const TEXTURE0: GLenum = 0x84C0;
pub const RGBA: GLenum = 0x1908;
pub const RGBA8: GLenum = 0x8058;
/// Desktop GL only (GLES can't read in BGRA without an extension).
pub const BGRA: GLenum = 0x80E1;
pub const UNSIGNED_BYTE: GLenum = 0x1401;
pub const FLOAT: GLenum = 0x1406;
pub const TEXTURE_MIN_FILTER: GLenum = 0x2801;
pub const TEXTURE_MAG_FILTER: GLenum = 0x2800;
pub const TEXTURE_WRAP_S: GLenum = 0x2802;
pub const TEXTURE_WRAP_T: GLenum = 0x2803;
pub const NEAREST: GLint = 0x2600;
pub const LINEAR: GLint = 0x2601;
pub const CLAMP_TO_EDGE: GLint = 0x812F;

pub const PACK_ALIGNMENT: GLenum = 0x0D05;
pub const PACK_ROW_LENGTH: GLenum = 0x0D02;
pub const PIXEL_PACK_BUFFER: GLenum = 0x88EB;
pub const PIXEL_PACK_BUFFER_BINDING: GLenum = 0x88ED;

pub const COLOR_BUFFER_BIT: GLbitfield = 0x4000;
pub const SCISSOR_TEST: GLenum = 0x0C11;
pub const BLEND: GLenum = 0x0BE2;
pub const DEPTH_TEST: GLenum = 0x0B71;
pub const STENCIL_TEST: GLenum = 0x0B90;
pub const CULL_FACE: GLenum = 0x0B44;

// State the presenter changes and hands back to the core (glGet* queries).
pub const DRAW_FRAMEBUFFER_BINDING: GLenum = 0x8CA6;
pub const VERTEX_ARRAY_BINDING: GLenum = 0x85B5;
pub const CURRENT_PROGRAM: GLenum = 0x8B8D;
pub const ACTIVE_TEXTURE: GLenum = 0x84E0;
pub const TEXTURE_BINDING_2D: GLenum = 0x8069;
pub const SAMPLER_BINDING: GLenum = 0x8919;
pub const VIEWPORT: GLenum = 0x0BA2;
pub const COLOR_WRITEMASK: GLenum = 0x0C23;
pub const COLOR_CLEAR_VALUE: GLenum = 0x0C22;

pub const VERTEX_SHADER: GLenum = 0x8B31;
pub const FRAGMENT_SHADER: GLenum = 0x8B30;
pub const COMPILE_STATUS: GLenum = 0x8B81;
pub const LINK_STATUS: GLenum = 0x8B82;
pub const TRIANGLE_STRIP: GLenum = 0x0005;
pub const ARRAY_BUFFER: GLenum = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: GLenum = 0x8893;

/// Declares a table of GL functions and its loader.
macro_rules! gl_table {
    ($(#[$doc:meta])* $table:ident { $($field:ident = $name:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        $(#[$doc])*
        pub struct $table {
            $(pub $field: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)*
        }

        impl $table {
            /// Loads every function with `f` (the context must be current).
            /// Fails on the first one missing.
            pub fn load(mut f: impl FnMut(&CStr) -> *const c_void) -> Result<$table, String> {
                Ok($table {
                    $($field: {
                        let p = f($name);
                        if p.is_null() {
                            return Err(format!("missing GL function: {}", $name.to_string_lossy()));
                        }
                        // SAFETY: the symbol has the signature from the GL specification.
                        unsafe { core::mem::transmute::<*const c_void, unsafe extern "system" fn($($arg),*) $(-> $ret)?>(p) }
                    },)*
                })
            }
        }
    };
}

gl_table! {
    /// What both platforms use: FBO, pixel reads and clearing.
    Gl {
        get_error = c"glGetError": fn() -> GLenum;
        get_string = c"glGetString": fn(GLenum) -> *const u8;
        get_integerv = c"glGetIntegerv": fn(GLenum, *mut GLint);
        gen_framebuffers = c"glGenFramebuffers": fn(GLsizei, *mut GLuint);
        delete_framebuffers = c"glDeleteFramebuffers": fn(GLsizei, *const GLuint);
        bind_framebuffer = c"glBindFramebuffer": fn(GLenum, GLuint);
        framebuffer_texture_2d = c"glFramebufferTexture2D": fn(GLenum, GLenum, GLenum, GLuint, GLint);
        framebuffer_renderbuffer = c"glFramebufferRenderbuffer": fn(GLenum, GLenum, GLenum, GLuint);
        check_framebuffer_status = c"glCheckFramebufferStatus": fn(GLenum) -> GLenum;
        gen_renderbuffers = c"glGenRenderbuffers": fn(GLsizei, *mut GLuint);
        delete_renderbuffers = c"glDeleteRenderbuffers": fn(GLsizei, *const GLuint);
        bind_renderbuffer = c"glBindRenderbuffer": fn(GLenum, GLuint);
        renderbuffer_storage = c"glRenderbufferStorage": fn(GLenum, GLenum, GLsizei, GLsizei);
        gen_textures = c"glGenTextures": fn(GLsizei, *mut GLuint);
        delete_textures = c"glDeleteTextures": fn(GLsizei, *const GLuint);
        bind_texture = c"glBindTexture": fn(GLenum, GLuint);
        tex_image_2d = c"glTexImage2D": fn(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, *const c_void);
        tex_parameteri = c"glTexParameteri": fn(GLenum, GLenum, GLint);
        read_pixels = c"glReadPixels": fn(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, *mut c_void);
        pixel_storei = c"glPixelStorei": fn(GLenum, GLint);
        bind_buffer = c"glBindBuffer": fn(GLenum, GLuint);
        viewport = c"glViewport": fn(GLint, GLint, GLsizei, GLsizei);
        clear_color = c"glClearColor": fn(GLfloat, GLfloat, GLfloat, GLfloat);
        clear = c"glClear": fn(GLbitfield);
        enable = c"glEnable": fn(GLenum);
        disable = c"glDisable": fn(GLenum);
    }
}

gl_table! {
    /// Drawing the FBO texture onto the screen (only Android uses it; Windows
    /// reads the pixels and the shell does the drawing).
    GlDraw {
        create_shader = c"glCreateShader": fn(GLenum) -> GLuint;
        shader_source = c"glShaderSource": fn(GLuint, GLsizei, *const *const c_char, *const GLint);
        compile_shader = c"glCompileShader": fn(GLuint);
        get_shaderiv = c"glGetShaderiv": fn(GLuint, GLenum, *mut GLint);
        get_shader_info_log = c"glGetShaderInfoLog": fn(GLuint, GLsizei, *mut GLsizei, *mut c_char);
        delete_shader = c"glDeleteShader": fn(GLuint);
        create_program = c"glCreateProgram": fn() -> GLuint;
        attach_shader = c"glAttachShader": fn(GLuint, GLuint);
        bind_attrib_location = c"glBindAttribLocation": fn(GLuint, GLuint, *const c_char);
        link_program = c"glLinkProgram": fn(GLuint);
        get_programiv = c"glGetProgramiv": fn(GLuint, GLenum, *mut GLint);
        delete_program = c"glDeleteProgram": fn(GLuint);
        use_program = c"glUseProgram": fn(GLuint);
        get_uniform_location = c"glGetUniformLocation": fn(GLuint, *const c_char) -> GLint;
        uniform1i = c"glUniform1i": fn(GLint, GLint);
        uniform4f = c"glUniform4f": fn(GLint, GLfloat, GLfloat, GLfloat, GLfloat);
        gen_vertex_arrays = c"glGenVertexArrays": fn(GLsizei, *mut GLuint);
        bind_vertex_array = c"glBindVertexArray": fn(GLuint);
        delete_vertex_arrays = c"glDeleteVertexArrays": fn(GLsizei, *const GLuint);
        active_texture = c"glActiveTexture": fn(GLenum);
        bind_sampler = c"glBindSampler": fn(GLuint, GLuint);
        color_mask = c"glColorMask": fn(GLboolean, GLboolean, GLboolean, GLboolean);
        draw_arrays = c"glDrawArrays": fn(GLenum, GLint, GLsizei);
        is_enabled = c"glIsEnabled": fn(GLenum) -> GLboolean;
        get_booleanv = c"glGetBooleanv": fn(GLenum, *mut GLboolean);
        get_floatv = c"glGetFloatv": fn(GLenum, *mut GLfloat);
    }
}

impl Gl {
    /// `glGetString` as text ("?" if the driver returns NULL).
    ///
    /// # Safety
    /// Context current on this thread.
    pub unsafe fn string(&self, name: GLenum) -> String {
        // SAFETY: context current; the driver returns a static string.
        unsafe {
            let p = (self.get_string)(name);
            if p.is_null() { "?".into() } else { CStr::from_ptr(p.cast()).to_string_lossy().into_owned() }
        }
    }
}

/// Framebuffer the core draws into.
pub struct Fbo {
    pub fbo: GLuint,
    pub texture: GLuint,
    pub depth: GLuint,
    pub width: u32,
    pub height: u32,
}

impl Fbo {
    /// Creates the FBO with a `width`x`height` color texture (the core's
    /// maximum size) and depth/stencil if requested, already cleared to black.
    ///
    /// # Safety
    /// Context current on this thread.
    pub unsafe fn new(gl: &Gl, width: u32, height: u32, depth: bool, stencil: bool) -> Result<Fbo, String> {
        let (w, h) = (width.max(1) as GLsizei, height.max(1) as GLsizei);
        let mut fbo = Fbo { fbo: 0, texture: 0, depth: 0, width: w as u32, height: h as u32 };
        // SAFETY: context current; the names generated here belong to this FBO.
        unsafe {
            (gl.gen_textures)(1, &mut fbo.texture);
            (gl.bind_texture)(TEXTURE_2D, fbo.texture);
            (gl.tex_image_2d)(TEXTURE_2D, 0, RGBA8 as GLint, w, h, 0, RGBA, UNSIGNED_BYTE, core::ptr::null());
            (gl.tex_parameteri)(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR);
            (gl.tex_parameteri)(TEXTURE_2D, TEXTURE_MAG_FILTER, LINEAR);
            (gl.tex_parameteri)(TEXTURE_2D, TEXTURE_WRAP_S, CLAMP_TO_EDGE);
            (gl.tex_parameteri)(TEXTURE_2D, TEXTURE_WRAP_T, CLAMP_TO_EDGE);
            (gl.bind_texture)(TEXTURE_2D, 0);

            (gl.gen_framebuffers)(1, &mut fbo.fbo);
            (gl.bind_framebuffer)(FRAMEBUFFER, fbo.fbo);
            (gl.framebuffer_texture_2d)(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, fbo.texture, 0);
            if depth || stencil {
                // Stencil alone doesn't exist as a portable format: it goes with depth.
                let (format, attachment) = if stencil {
                    (DEPTH24_STENCIL8, DEPTH_STENCIL_ATTACHMENT)
                } else {
                    (DEPTH_COMPONENT24, DEPTH_ATTACHMENT)
                };
                (gl.gen_renderbuffers)(1, &mut fbo.depth);
                (gl.bind_renderbuffer)(RENDERBUFFER, fbo.depth);
                (gl.renderbuffer_storage)(RENDERBUFFER, format, w, h);
                (gl.bind_renderbuffer)(RENDERBUFFER, 0);
                (gl.framebuffer_renderbuffer)(FRAMEBUFFER, attachment, RENDERBUFFER, fbo.depth);
            }
            let status = (gl.check_framebuffer_status)(FRAMEBUFFER);
            if status != FRAMEBUFFER_COMPLETE {
                (gl.bind_framebuffer)(FRAMEBUFFER, 0);
                fbo.delete(gl);
                return Err(format!("FBO {w}x{h} incomplete (status 0x{status:x})"));
            }
            (gl.viewport)(0, 0, w, h);
            (gl.clear_color)(0.0, 0.0, 0.0, 1.0);
            (gl.clear)(COLOR_BUFFER_BIT);
            (gl.bind_framebuffer)(FRAMEBUFFER, 0);
        }
        Ok(fbo)
    }

    /// # Safety
    /// Context current on this thread (the same one that created the FBO).
    pub unsafe fn delete(&self, gl: &Gl) {
        // SAFETY: names created in `new`; zero is ignored by GL.
        unsafe {
            (gl.delete_framebuffers)(1, &self.fbo);
            (gl.delete_textures)(1, &self.texture);
            if self.depth != 0 {
                (gl.delete_renderbuffers)(1, &self.depth);
            }
        }
    }
}

/// Rectangle (x, y, width, height) where the `w`x`h` image fits whole on a
/// `screen_w`x`screen_h` screen keeping its aspect ratio, centered (bars on the
/// leftover space). Same visual result as the software letterboxed buffer.
pub fn fit(w: u32, h: u32, screen_w: u32, screen_h: u32) -> (i32, i32, i32, i32) {
    if w == 0 || h == 0 || screen_w == 0 || screen_h == 0 {
        return (0, 0, screen_w as i32, screen_h as i32);
    }
    let scale = (screen_w as f64 / w as f64).min(screen_h as f64 / h as f64);
    let vw = ((w as f64 * scale).round() as i32).min(screen_w as i32);
    let vh = ((h as f64 * scale).round() as i32).min(screen_h as i32);
    ((screen_w as i32 - vw) / 2, (screen_h as i32 - vh) / 2, vw, vh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_keeps_the_aspect() {
        // 320x240 (4:3) on a 2400x1080 screen: bars on the sides.
        assert_eq!(fit(320, 240, 2400, 1080), (480, 0, 1440, 1080));
        // In portrait: bars at the top and bottom.
        assert_eq!(fit(320, 240, 1080, 2400), (0, 795, 1080, 810));
        assert_eq!(fit(320, 240, 640, 480), (0, 0, 640, 480));
        assert_eq!(fit(0, 240, 640, 480), (0, 0, 640, 480));
    }

    #[test]
    fn load_reports_the_missing_function() {
        let err = Gl::load(|name| if name == c"glReadPixels" { core::ptr::null() } else { core::ptr::dangling() });
        assert_eq!(err.err().as_deref(), Some("missing GL function: glReadPixels"));
    }
}

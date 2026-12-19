//! Renders libmpv video frames into an OpenGL texture that Slint shows as an image.

use glow::HasContext;
use libmpv2::render::{
    mpv_render_update, OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType,
};
use libmpv2::Mpv;
use std::ffi::{c_void, CStr, CString};

type Loader<'a> = &'a dyn Fn(&CStr) -> *const c_void;

/// mpv resolves every GL function while the render context is created, so the
/// loader only has to live for that call; `ctx` is the address of a `Loader` on the stack.
fn get_proc_address(ctx: &usize, name: &str) -> *mut c_void {
    let loader = unsafe { &*(*ctx as *const Loader) };
    let name = CString::new(name).expect("GL function names have no NUL");
    loader(&name) as *mut c_void
}

pub struct VideoRenderer {
    gl: glow::Context,
    ctx: RenderContext<'static>,
    fbo: glow::Framebuffer,
    texture: Option<(glow::Texture, u32, u32)>,
}

impl VideoRenderer {
    /// Must be called with Slint's OpenGL context current (in `RenderingSetup`).
    pub fn new(
        mpv: &'static Mpv,
        loader: Loader,
        on_frame: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let gl = unsafe { glow::Context::from_loader_function_cstr(|name| loader(name)) };
        let ctx_addr = &loader as *const Loader as usize;
        let mut ctx = mpv
            .create_render_context(vec![
                RenderParam::ApiType(RenderParamApiType::OpenGl),
                RenderParam::InitParams(OpenGLInitParams {
                    get_proc_address,
                    ctx: ctx_addr,
                }),
            ])
            .map_err(|e| format!("mpv render context: {e}"))?;
        ctx.set_update_callback(on_frame);
        let fbo = unsafe { gl.create_framebuffer()? };
        Ok(Self {
            gl,
            ctx,
            fbo,
            texture: None,
        })
    }

    /// Draws the latest frame at `width` x `height`. Returns a new image only when
    /// the texture had to be (re)created; otherwise the shown texture was updated in place.
    pub fn render(&mut self, width: u32, height: u32) -> Option<slint::Image> {
        if width == 0 || height == 0 {
            return None;
        }
        let gl = &self.gl;
        let mut new_image = None;
        unsafe {
            let prev_fbo = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) as u32;
            let mut prev_viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut prev_viewport);

            if self.texture.map(|(_, w, h)| (w, h)) != Some((width, height)) {
                if let Some((old, _, _)) = self.texture.take() {
                    gl.delete_texture(old);
                }
                let tex = gl.create_texture().expect("create texture");
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    width as i32,
                    height as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::LINEAR as i32,
                );
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.bind_texture(glow::TEXTURE_2D, None);
                self.texture = Some((tex, width, height));
                new_image = Some(
                    slint::BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(
                        tex.0,
                        (width, height).into(),
                    )
                    .origin(slint::BorrowedOpenGLTextureOrigin::BottomLeft)
                    .build(),
                );
            }

            let has_frame = self
                .ctx
                .update()
                .is_ok_and(|f| f & mpv_render_update::Frame != 0);
            if has_frame || new_image.is_some() {
                let _ = self.ctx.render::<usize>(
                    self.fbo.0.get() as i32,
                    width as i32,
                    height as i32,
                    false,
                );
            }

            gl.bind_framebuffer(
                glow::FRAMEBUFFER,
                std::num::NonZeroU32::new(prev_fbo).map(glow::NativeFramebuffer),
            );
            let [x, y, w, h] = prev_viewport;
            gl.viewport(x, y, w, h);
            // mpv leaves scissoring on, which would clip Slint's background clear.
            gl.disable(glow::SCISSOR_TEST);
        }
        new_image
    }
}

impl Drop for VideoRenderer {
    fn drop(&mut self) {
        unsafe {
            if let Some((tex, _, _)) = self.texture.take() {
                self.gl.delete_texture(tex);
            }
            self.gl.delete_framebuffer(self.fbo);
        }
    }
}

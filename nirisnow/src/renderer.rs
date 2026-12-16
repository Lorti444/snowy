//! Рендер через EGL + OpenGL ES 3.0 с предумноженной альфой.

use std::{ffi::c_void, mem, num::NonZeroUsize};

use anyhow::{anyhow, bail, Context as _, Result};
use glow::HasContext;
use khronos_egl as egl;
use wayland_client::{protocol::wl_surface::WlSurface, Proxy};
use wayland_egl::WlEglSurface;

use crate::{config::Palette, niri::Rect, physics::Cap, physics::Sprite};

type Egl = egl::DynamicInstance<egl::EGL1_4>;

/// Круг с мягким краем на каждую частицу (instancing).
const FLAKE_VS: &str = r#"#version 300 es
layout(location = 0) in vec4 a_sprite; // x, y, радиус, альфа
uniform vec2 u_size;
out vec2 v_offset;
out float v_radius;
out float v_alpha;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    float r = a_sprite.z + 1.0;
    v_offset = corner * r;
    v_radius = a_sprite.z;
    v_alpha = a_sprite.w;
    vec2 p = (a_sprite.xy + v_offset) / u_size * 2.0 - 1.0;
    gl_Position = vec4(p.x, -p.y, 0.0, 1.0);
}
"#;

const FLAKE_FS: &str = r#"#version 300 es
precision mediump float;
uniform vec4 u_color;
in vec2 v_offset;
in float v_radius;
in float v_alpha;
out vec4 color;
void main() {
    float d = length(v_offset);
    float a = (1.0 - smoothstep(v_radius * 0.4, v_radius + 0.6, d)) * v_alpha * u_color.a;
    color = vec4(u_color.rgb * a, a);
}
"#;

/// Треугольники (шапки, сосульки, отладочные рамки). Вершина: x, y, альфа, t.
/// t: 0 гребень, 0.5 середина, 1 тень; -1 цвет рамки; -2 блик.
const SOLID_VS: &str = r#"#version 300 es
layout(location = 0) in vec4 a_vertex;
uniform vec2 u_size;
out float v_alpha;
out float v_t;
void main() {
    v_alpha = a_vertex.z;
    v_t = a_vertex.w;
    vec2 p = a_vertex.xy / u_size * 2.0 - 1.0;
    gl_Position = vec4(p.x, -p.y, 0.0, 1.0);
}
"#;

const SOLID_FS: &str = r#"#version 300 es
precision mediump float;
uniform vec4 u_color;
uniform vec3 u_top;
uniform vec3 u_shadow;
uniform float u_glint;
in float v_alpha;
in float v_t;
out vec4 color;
void main() {
    vec3 rgb;
    float a = v_alpha;
    if (v_t < -1.5) {
        rgb = vec3(1.0);
        a = min(a * u_glint, 1.0);
    } else if (v_t < 0.0) {
        rgb = u_color.rgb;
    } else {
        rgb = v_t < 0.5 ? mix(u_top, u_color.rgb, v_t * 2.0)
                        : mix(u_color.rgb, u_shadow, (v_t - 0.5) * 2.0);
        a *= u_color.a;
    }
    color = vec4(rgb * a, a);
}
"#;

pub struct Target {
    // Порядок важен: EGL-поверхность уничтожается раньше нативного окна.
    surface: egl::Surface,
    window: WlEglSurface,
    size: (i32, i32),
}

struct Program {
    id: glow::Program,
    u_size: Option<glow::UniformLocation>,
    u_color: Option<glow::UniformLocation>,
    u_top: Option<glow::UniformLocation>,
    u_shadow: Option<glow::UniformLocation>,
    u_glint: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
}

struct Pipeline {
    flakes: Program,
    solid: Program,
}

pub struct Renderer {
    egl: Egl,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
    gl: Option<(glow::Context, Pipeline)>,
    scratch: Vec<f32>,
}

impl Renderer {
    /// # Safety
    /// `wl_display` обязан быть живым `wl_display*` всё время жизни рендера.
    pub unsafe fn new(wl_display: *mut c_void) -> Result<Self> {
        let egl = unsafe { Egl::load_required() }
            .map_err(|e| anyhow!("не загрузить libEGL.so.1: {e}"))?;
        let display = unsafe { egl.get_display(wl_display) }.context("EGL: нет дисплея")?;
        egl.initialize(display).context("eglInitialize")?;
        egl.bind_api(egl::OPENGL_ES_API).context("eglBindAPI")?;

        let attrs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::NONE,
        ];
        let config = egl
            .choose_first_config(display, &attrs)
            .context("eglChooseConfig")?
            .context("нет EGL-конфига RGBA8888 с OpenGL ES 3")?;
        let context = egl
            .create_context(
                display,
                config,
                None,
                &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
            )
            .context("eglCreateContext")?;
        Ok(Renderer {
            egl,
            display,
            config,
            context,
            gl: None,
            scratch: Vec::new(),
        })
    }

    pub fn create_target(&self, surface: &WlSurface, width: i32, height: i32) -> Result<Target> {
        let window = WlEglSurface::new(surface.id(), width, height).context("wl_egl_window")?;
        let egl_surface = unsafe {
            self.egl.create_window_surface(
                self.display,
                self.config,
                window.ptr() as egl::NativeWindowType,
                None,
            )
        }
        .context("eglCreateWindowSurface")?;
        Ok(Target {
            surface: egl_surface,
            window,
            size: (width, height),
        })
    }

    pub fn destroy_target(&self, target: Target) {
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_surface(self.display, target.surface);
        drop(target.window);
    }

    /// Рисует кадр и отдаёт его композитору (`eglSwapBuffers` делает commit).
    ///
    /// `logical` — размер монитора в логических px, `physical` — размер буфера.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        target: &mut Target,
        logical: (f32, f32),
        physical: (i32, i32),
        palette: &Palette,
        sprites: &[Sprite],
        caps: &[&Cap],
        outlines: &[Rect],
    ) -> Result<()> {
        if target.size != physical {
            target.window.resize(physical.0, physical.1, 0, 0);
            target.size = physical;
        }
        self.egl
            .make_current(
                self.display,
                Some(target.surface),
                Some(target.surface),
                Some(self.context),
            )
            .context("eglMakeCurrent")?;
        // Темп задаём сами по frame callback; блокироваться в swap нельзя:
        // выключенный монитор иначе остановил бы все остальные.
        self.egl
            .swap_interval(self.display, 0)
            .context("eglSwapInterval")?;

        if self.gl.is_none() {
            let gl = unsafe {
                glow::Context::from_loader_function(|name| {
                    self.egl
                        .get_proc_address(name)
                        .map_or(std::ptr::null(), |f| f as *const c_void)
                })
            };
            let pipeline = unsafe { Pipeline::new(&gl)? };
            self.gl = Some((gl, pipeline));
        }
        let (gl, pipeline) = self.gl.as_ref().context("нет GL")?;

        unsafe {
            gl.viewport(0, 0, physical.0, physical.1);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            // Шапки и рамки.
            let v = &mut self.scratch;
            v.clear();
            for cap in caps {
                push_cap(v, cap, palette.glint > 0.01);
                push_icicles(v, cap);
            }
            pipeline
                .solid
                .draw_triangles(gl, logical, palette.flake, palette, v);

            if !outlines.is_empty() {
                v.clear();
                for r in outlines {
                    for (x, y, w, h) in [
                        (r.x, r.y, r.w, 2.0),
                        (r.x, r.y + r.h - 2.0, r.w, 2.0),
                        (r.x, r.y, 2.0, r.h),
                        (r.x + r.w - 2.0, r.y, 2.0, r.h),
                    ] {
                        push_quad(
                            v,
                            [x, y, 1.0, -1.0],
                            [x + w, y, 1.0, -1.0],
                            [x, y + h, 1.0, -1.0],
                            [x + w, y + h, 1.0, -1.0],
                        );
                    }
                }
                pipeline
                    .solid
                    .draw_triangles(gl, logical, [1.0, 0.1, 0.1, 1.0], palette, v);
            }

            // Снежинки.
            v.clear();
            for s in sprites {
                v.extend_from_slice(&[s.x, s.y, s.radius, s.alpha]);
            }
            if !sprites.is_empty() {
                pipeline.flakes.bind(gl, logical, palette.flake, v);
                gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, sprites.len() as i32);
            }
        }

        self.egl
            .swap_buffers(self.display, target.surface)
            .context("eglSwapBuffers")?;
        Ok(())
    }
}

/// Два треугольника: верх-лево, верх-право, низ-лево, низ-право.
fn push_quad(v: &mut Vec<f32>, tl: [f32; 4], tr: [f32; 4], bl: [f32; 4], br: [f32; 4]) {
    for p in [tl, tr, bl, tr, br, bl] {
        v.extend_from_slice(&p);
    }
}

/// Переливающаяся яркость блика вдоль гребня: 0.1..1.
fn shimmer(x: f32) -> f32 {
    0.55 + 0.45 * (x * 0.09).sin() * (x * 0.031 + 1.0).sin()
}

fn push_cap(v: &mut Vec<f32>, cap: &Cap, glint: bool) {
    let n = cap.heights.len();
    let top = cap.rect.y;
    // Точка профиля: (x, высота, y основания). Основание идёт по скруглённой
    // кромке окна, поэтому у углов снег лежит на окне, а не висит в воздухе.
    let point = |i: usize| -> (f32, f32, f32) {
        if i == 0 {
            (cap.rect.x, 0.0, top + cap.drop_at(0.0))
        } else if i > n {
            (cap.rect.x + cap.rect.w, 0.0, top + cap.drop_at(cap.rect.w))
        } else {
            let x = cap.cell_x(i - 1);
            // Лёгкая бугристость, чтобы сугроб не выглядел ровной полосой.
            let bump = 1.0 + 0.10 * (x * 0.21).sin() + 0.07 * (x * 0.57).sin();
            (
                x,
                cap.heights[i - 1] * bump,
                top + cap.drop_at(x - cap.rect.x),
            )
        }
    };
    for i in 0..=n {
        if (i >= 1 && cap.hidden[i - 1]) || (i < n && cap.hidden[i]) {
            continue;
        }
        let (x0, h0, b0) = point(i);
        let (x1, h1, b1) = point(i + 1);
        if h0 < 0.3 && h1 < 0.3 {
            continue;
        }
        let (y0, y1) = (b0 - h0, b1 - h1);
        let (a0, a1) = ((h0 / 1.5).min(1.0), (h1 / 1.5).min(1.0));
        // Тело сугроба: сверху цвет гребня, снизу холодная тень.
        push_quad(
            v,
            [x0, y0, a0, 0.0],
            [x1, y1, a1, 0.0],
            [x0, b0 + 1.5, a0, 1.0],
            [x1, b1 + 1.5, a1, 1.0],
        );
        // Мягкая кромка шириной 1.2 px над гребнем.
        push_quad(
            v,
            [x0, y0 - 1.2, 0.0, 0.0],
            [x1, y1 - 1.2, 0.0, 0.0],
            [x0, y0, a0, 0.0],
            [x1, y1, a1, 0.0],
        );
        // Блик: тонкая полоска под гребнем, угасающая вниз.
        if glint {
            push_quad(
                v,
                [x0, y0 + 0.3, a0 * shimmer(x0), -2.0],
                [x1, y1 + 0.3, a1 * shimmer(x1), -2.0],
                [x0, y0 + 2.8, 0.0, -2.0],
                [x1, y1 + 2.8, 0.0, -2.0],
            );
        }
    }
}

/// Сосульки висят под нижней кромкой окна: у основания плотнее, к острию прозрачнее.
fn push_icicles(v: &mut Vec<f32>, cap: &Cap) {
    let base = cap.rect.y + cap.rect.h;
    for ic in &cap.icicles {
        if ic.len < 1.5 {
            continue;
        }
        let x = cap.rect.x + ic.x;
        let half = ic.w * 0.5;
        let mid = ic.len * 0.55;
        push_quad(
            v,
            [x - half, base - 0.5, 0.85, 0.8],
            [x + half, base - 0.5, 0.85, 0.8],
            [x - half * 0.45, base + mid, 0.6, 0.9],
            [x + half * 0.45, base + mid, 0.6, 0.9],
        );
        for p in [
            [x - half * 0.45, base + mid, 0.6, 0.9],
            [x + half * 0.45, base + mid, 0.6, 0.9],
            [x, base + ic.len, 0.12, 1.0],
        ] {
            v.extend_from_slice(&p);
        }
    }
}

fn bytes(v: &[f32]) -> &[u8] {
    // SAFETY: f32 не имеет паддинга, выравнивание u8 не строже.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), mem::size_of_val(v)) }
}

impl Program {
    unsafe fn new(
        gl: &glow::Context,
        vs: &str,
        fs: &str,
        components: i32,
        divisor: u32,
    ) -> Result<Self> {
        unsafe {
            let id = gl.create_program().map_err(|e| anyhow!(e))?;
            for (kind, source) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                let shader = gl.create_shader(kind).map_err(|e| anyhow!(e))?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    bail!("шейдер: {}", gl.get_shader_info_log(shader));
                }
                gl.attach_shader(id, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                bail!("линковка: {}", gl.get_program_info_log(id));
            }
            let vao = gl.create_vertex_array().map_err(|e| anyhow!(e))?;
            let vbo = gl.create_buffer().map_err(|e| anyhow!(e))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let stride = components * mem::size_of::<f32>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, components, glow::FLOAT, false, stride, 0);
            gl.vertex_attrib_divisor(0, divisor);
            Ok(Program {
                u_size: gl.get_uniform_location(id, "u_size"),
                u_color: gl.get_uniform_location(id, "u_color"),
                u_top: gl.get_uniform_location(id, "u_top"),
                u_shadow: gl.get_uniform_location(id, "u_shadow"),
                u_glint: gl.get_uniform_location(id, "u_glint"),
                id,
                vao,
                vbo,
            })
        }
    }

    unsafe fn bind(&self, gl: &glow::Context, size: (f32, f32), color: [f32; 4], data: &[f32]) {
        unsafe {
            gl.use_program(Some(self.id));
            gl.uniform_2_f32(self.u_size.as_ref(), size.0, size.1);
            gl.uniform_4_f32(
                self.u_color.as_ref(),
                color[0],
                color[1],
                color[2],
                color[3],
            );
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(data), glow::STREAM_DRAW);
        }
    }

    unsafe fn draw_triangles(
        &self,
        gl: &glow::Context,
        size: (f32, f32),
        color: [f32; 4],
        palette: &Palette,
        data: &[f32],
    ) {
        if let Some(count) = NonZeroUsize::new(data.len() / 4) {
            unsafe {
                self.bind(gl, size, color, data);
                if let (Some(top), Some(shadow), Some(glint)) = (
                    self.u_top.as_ref(),
                    self.u_shadow.as_ref(),
                    self.u_glint.as_ref(),
                ) {
                    let (t, sh) = (palette.top, palette.shadow);
                    gl.uniform_3_f32(Some(top), t[0], t[1], t[2]);
                    gl.uniform_3_f32(Some(shadow), sh[0], sh[1], sh[2]);
                    gl.uniform_1_f32(Some(glint), palette.glint);
                }
                gl.draw_arrays(glow::TRIANGLES, 0, count.get() as i32);
            }
        }
    }
}

impl Pipeline {
    unsafe fn new(gl: &glow::Context) -> Result<Self> {
        unsafe {
            Ok(Pipeline {
                flakes: Program::new(gl, FLAKE_VS, FLAKE_FS, 4, 1)?,
                solid: Program::new(gl, SOLID_VS, SOLID_FS, 4, 0)?,
            })
        }
    }
}

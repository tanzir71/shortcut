use super::fonts::Fonts;
use windows::{
    core::w,
    Win32::{Graphics::DirectWrite::*, UI::Shell::SHCreateMemStream},
};
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::{HMODULE, HWND, POINT},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, IDXGIDevice},
        },
    },
};
use windows_numerics::Vector4;
use windows_numerics::{Matrix3x2, Vector2};
pub struct Renderer {
    device: IDCompositionDevice3,
    _target: IDCompositionTarget,
    body: IDCompositionVisual2,
    shadow_body: IDCompositionVisual2,
    clip: IDCompositionRectangleClip,
    opacity: IDCompositionEffectGroup,
    fonts: Fonts,
}
impl Renderer {
    pub unsafe fn new(hwnd: isize, panel: bool) -> Result<Self> {
        let mut d3d = None;
        let hardware = D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d3d),
            None,
            None,
        );
        let warp = hardware.is_err();
        if warp {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )?;
        }
        let d3d = d3d.expect("successful D3D creation");
        let dxgi: IDXGIDevice = d3d.cast()?;
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let d2d = factory.CreateDevice(&dxgi)?;
        let desktop: IDCompositionDesktopDevice = DCompositionCreateDevice3(&d2d)?;
        let device: IDCompositionDevice3 = desktop.cast()?;
        let target = desktop.CreateTargetForHwnd(HWND(hwnd as *mut _), true)?;
        let root = device.CreateVisual()?;
        let body = device.CreateVisual()?;
        let clip = device.CreateRectangleClip()?;
        body.SetClip(&clip)?;
        let opacity = device.CreateEffectGroup()?;
        root.SetEffect(&opacity)?;
        let shadow_body = device.CreateVisual()?;
        shadow_body.SetClip(&clip)?;
        if panel {
            let shadow = device.CreateShadowEffect()?;
            shadow.SetColor(&Vector4 {
                X: 0.,
                Y: 0.,
                Z: 0.,
                W: 0.32,
            })?;
            shadow.SetStandardDeviation2(12.)?;
            let container = device.CreateVisual()?;
            container.SetEffect(&shadow)?;
            container.SetOffsetY2(6.)?;
            container.AddVisual(&shadow_body, false, None)?;
            root.AddVisual(&container, false, None)?;
        }
        root.AddVisual(&body, true, None)?;
        target.SetRoot(&root)?;
        Ok(Self {
            device,
            _target: target,
            body,
            shadow_body,
            clip,
            opacity,
            fonts: Fonts::new()?,
        })
    }
    pub unsafe fn paint(
        &self,
        w: f32,
        h: f32,
        scale: f32,
        draw: impl FnOnce(&Canvas) -> Result<()>,
    ) -> Result<()> {
        let surface = self.device.CreateSurface(
            (w * scale).ceil() as _,
            (h * scale).ceil() as _,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        let mut offset = POINT::default();
        let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut offset)?;
        dc.SetDpi(96. * scale, 96. * scale);
        dc.Clear(Some(&color(0, 0.)));
        dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let c = Canvas {
            dc,
            fonts: &self.fonts,
            x: offset.x as f32 / scale,
            y: offset.y as f32 / scale,
        };
        c.translate(0., 0.);
        let result = draw(&c);
        surface.EndDraw()?;
        result?;
        self.body.SetContent(&surface)?;
        self.shadow_body.SetContent(&surface)?;
        self.device.Commit()
    }
    // Keep the bottom edge fixed while the top and both sides grow.
    pub unsafe fn reveal(
        &self,
        from: Shape,
        to: Shape,
        scale: f32,
        duration: f64,
        fade: Option<(f32, f32)>,
    ) -> Result<()> {
        let bind = |a: f32, b: f32| -> Result<IDCompositionAnimation> {
            let anim = self.device.CreateAnimation()?;
            if duration > 0. && a != b {
                let step = duration / 40.;
                for i in 0..40 {
                    let v = |j| a + (b - a) * ease(j as f32 / 40.);
                    anim.AddCubic(
                        step * i as f64,
                        v(i),
                        (v(i + 1) - v(i)) / step as f32,
                        0.,
                        0.,
                    )?;
                }
            } else {
                anim.AddCubic(0., b, 0., 0., 0.)?;
            }
            anim.End(duration, b)?;
            Ok(anim)
        };
        if let Some((a, b)) = fade {
            self.opacity.SetOpacity(&bind(a, b)?)?
        } else {
            self.opacity.SetOpacity2(1.)?
        }
        let edge = |a, b| {
            bind(
                if fade.is_some() { b * scale } else { a * scale },
                b * scale,
            )
        };
        let c = &self.clip;
        c.SetLeft(&edge(from.x, to.x)?)?;
        c.SetRight(&edge(from.x + from.w, to.x + to.w)?)?;
        c.SetTop(&edge(from.y, to.y)?)?;
        c.SetBottom(&edge(from.y + from.h, to.y + to.h)?)?;
        let r = edge(from.r, to.r)?;
        c.SetTopLeftRadiusX(&r)?;
        c.SetTopLeftRadiusY(&r)?;
        c.SetTopRightRadiusX(&r)?;
        c.SetTopRightRadiusY(&r)?;
        c.SetBottomLeftRadiusX(&r)?;
        c.SetBottomLeftRadiusY(&r)?;
        c.SetBottomRightRadiusX(&r)?;
        c.SetBottomRightRadiusY(&r)?;
        self.device.Commit()
    }
}
fn ease(x: f32) -> f32 {
    let (mut l, mut h) = (0., 1.);
    for _ in 0..14 {
        let t = (l + h) * 0.5;
        if 0.6 * t * (1. - t) * (1. - t) + t * t * t < x {
            l = t
        } else {
            h = t
        }
    }
    h * h * (3. - 2. * h)
}
#[derive(Clone, Copy, Default)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
}
impl Shape {
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}
pub fn shape(x: f32, y: f32, w: f32, h: f32, r: f32) -> Shape {
    Shape { x, y, w, h, r }
}
pub const BG: u32 = 0x050506;
pub const FG: u32 = 0xf5f5f3;
pub const MUTED: u32 = 0x9a9aa0;
pub const RAISED: u32 = 0x1c1c1e;
pub const TRACK: u32 = 0x2c2c2f;
pub const SIGNAL: u32 = 0xc6f24e;
fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (rgb >> 16) as f32 / 255.,
        g: ((rgb >> 8) & 255) as f32 / 255.,
        b: (rgb & 255) as f32 / 255.,
        a,
    }
}
pub struct Canvas<'a> {
    dc: ID2D1DeviceContext,
    fonts: &'a Fonts,
    x: f32,
    y: f32,
}
impl Canvas<'_> {
    unsafe fn translate(&self, x: f32, y: f32) {
        self.dc.SetTransform(&Matrix3x2 {
            M11: 1.,
            M12: 0.,
            M21: 0.,
            M22: 1.,
            M31: x + self.x,
            M32: y + self.y,
        })
    }
    pub unsafe fn fill(&self, s: Shape, rgb: u32, alpha: f32) -> Result<()> {
        let brush = self.dc.CreateSolidColorBrush(&color(rgb, alpha), None)?;
        self.dc.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: s.x,
                    top: s.y,
                    right: s.x + s.w,
                    bottom: s.y + s.h,
                },
                radiusX: s.r,
                radiusY: s.r,
            },
            &brush,
        );
        Ok(())
    }
    pub unsafe fn label(
        &self,
        text: &str,
        x: f32,
        y: f32,
        width: f32,
        ink: u32,
        mono: bool,
    ) -> Result<f32> {
        let size = if mono { 11. } else { 12. };
        let line = if mono { 14. } else { 16. };
        let format = self.fonts.factory.CreateTextFormat(
            if mono { w!("Geist Mono") } else { w!("Geist") },
            self.fonts.collection(),
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, size)?;
        let sign = self.fonts.factory.CreateEllipsisTrimmingSign(&format)?;
        format.SetTrimming(
            &DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            },
            &sign,
        )?;
        let layout = self.fonts.factory.CreateTextLayout(
            &text.encode_utf16().collect::<Vec<_>>(),
            &format,
            width,
            line,
        )?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        if ink != 0 {
            let base: ID2D1RenderTarget = self.dc.cast()?;
            let brush = base.CreateSolidColorBrush(&color(ink, 1.), None)?;
            base.DrawTextLayout(
                Vector2 { X: x, Y: y },
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(m.width.ceil().min(width))
    }
    pub unsafe fn icon(&self, svg: &str, x: f32, y: f32, signal: bool) -> Result<()> {
        let data = svg
            .split("<metadata>")
            .next()
            .unwrap()
            .split("</svg>")
            .next()
            .unwrap()
            .replace("currentColor", if signal { "#C6F24E" } else { "#9A9AA0" })
            .replace("=\"24\"", "=\"14\"")
            .replace("1.75", "2.5")
            + "</svg>";
        let stream = SHCreateMemStream(Some(data.as_bytes()))
            .ok_or_else(windows::core::Error::from_thread)?;
        let dc: ID2D1DeviceContext5 = self.dc.cast()?;
        let svg = dc.CreateSvgDocument(
            &stream,
            D2D_SIZE_F {
                width: 14.,
                height: 14.,
            },
        )?;
        self.translate(x, y);
        dc.DrawSvgDocument(&svg);
        self.translate(0., 0.);
        Ok(())
    }
    pub unsafe fn app(&self, name: &str, path: &str, x: f32, y: f32, ink: u32) -> Result<()> {
        if let Some(pixels) = crate::icons::pixels(path) {
            let base: ID2D1RenderTarget = self.dc.cast()?;
            let bitmap = base.CreateBitmap(
                D2D_SIZE_U {
                    width: 32,
                    height: 32,
                },
                Some(pixels.as_ptr().cast()),
                128,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )?;
            base.DrawBitmap(
                &bitmap,
                Some(&D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + 14.,
                    bottom: y + 14.,
                }),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        } else {
            self.fill(shape(x, y, 14., 14., 4.), ink, 1.)?;
            let letter = if name == "Windows Terminal" {
                "T".into()
            } else {
                name.chars().take(1).collect::<String>().to_uppercase()
            };
            self.label(&letter, x + 3.5, y, 11., BG, true)?;
        }
        Ok(())
    }
}

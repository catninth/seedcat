use std::path::Path;

use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{D2D1_RENDER_TARGET_PROPERTIES, ID2D1RenderTarget};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapEncoderNoCache,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::{HSTRING, Result};

use crate::geometry::{Rect, Size};
use crate::layout::Item;
use crate::node::Content;
use crate::painter::{Canvas, Graphics};
use crate::theme::{Theme, Tint};
use crate::ui::Ui;

pub struct Capture {
    factory: IWICImagingFactory,
    bitmap: IWICBitmap,
    pub target: ID2D1RenderTarget,
}

impl Capture {
    pub fn new(graphics: &Graphics, size: Size, scale: f32) -> Result<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let bitmap = factory.CreateBitmap((size.width * scale) as u32, (size.height * scale) as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0 * scale,
                dpiY: 96.0 * scale,
                ..Default::default()
            };
            let target = graphics.factory.CreateWicBitmapRenderTarget(&bitmap, &properties)?;
            Ok(Self { factory, bitmap, target })
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        unsafe {
            let stream = self.factory.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
            let encoder = self.factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            frame.Initialize(None)?;
            frame.WriteSource(&self.bitmap, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()
        }
    }
}

impl<S> Ui<S> {
    pub fn place_of(&self, words: &str) -> Option<Rect> {
        let named = |item: &&Item<S>| item.access.label.as_deref() == Some(words);
        let shows = |item: &&Item<S>| matches!(&item.content, Content::Text(text) if &*text.text == words);
        let field = |item: &&Item<S>| named(item) && matches!(item.content, Content::Field(_));
        let found = self.items.iter().rfind(field).or_else(|| self.items.iter().rfind(shows)).or_else(|| self.items.iter().rfind(named))?;
        Some(found.rect)
    }

    pub fn save(&self, theme: Theme, scale: f32, path: &Path) -> Result<()> {
        let capture = Capture::new(&self.graphics, self.size(), scale)?;
        let canvas = Canvas::new(&self.graphics, &capture.target, theme)?;
        unsafe { capture.target.BeginDraw() };
        canvas.clear(Tint::Surface);
        self.paint(&canvas);
        unsafe { capture.target.EndDraw(None, None)? };
        capture.save(path)
    }
}

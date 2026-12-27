use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CONTAINER_TYPE_WOFF2, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, DWRITE_FONT_AXIS_TAG_WEIGHT, DWRITE_FONT_AXIS_VALUE, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC,
    DWRITE_FONT_SIMULATIONS_NONE, DWRITE_UNICODE_RANGE, DWriteCreateFactory, IDWriteFactory6, IDWriteFontCollection, IDWriteFontFallback, IDWriteFontFile, IDWriteFontSetBuilder1,
    IDWriteInMemoryFontFileLoader,
};
use windows::core::{HSTRING, Interface, Result};

const EXTENDED_LATIN: [DWRITE_UNICODE_RANGE; 2] = [DWRITE_UNICODE_RANGE { first: 0x100, last: 0x2ff }, DWRITE_UNICODE_RANGE { first: 0x1e00, last: 0x1eff }];
const DISPLAY_AXES: [DWRITE_FONT_AXIS_VALUE; 2] =
    [DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT, value: 700.0 }, DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, value: 22.0 }];

pub struct FontFace {
    pub family: HSTRING,
    pub collection: IDWriteFontCollection,
    pub fallback: IDWriteFontFallback,
}

pub struct Fonts {
    pub factory: IDWriteFactory6,
    pub text: FontFace,
    pub display: FontFace,
    _loader: IDWriteInMemoryFontFileLoader,
}

impl Fonts {
    pub fn load() -> Result<Self> {
        unsafe {
            let factory: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            let face = |latin, extended, axes| face(&factory, &loader, latin, extended, axes);
            let text = face(include_bytes!("../../../assets/fonts/figtree_latin.woff2"), include_bytes!("../../../assets/fonts/figtree_latin_ext.woff2"), &[])?;
            let display = face(include_bytes!("../../../assets/fonts/bricolage_latin.woff2"), include_bytes!("../../../assets/fonts/bricolage_latin_ext.woff2"), &DISPLAY_AXES)?;
            Ok(Self { factory, text, display, _loader: loader })
        }
    }
}

unsafe fn face(factory: &IDWriteFactory6, loader: &IDWriteInMemoryFontFileLoader, latin: &[u8], extended: &[u8], axes: &[DWRITE_FONT_AXIS_VALUE]) -> Result<FontFace> {
    unsafe {
        let (extended_family, extended) = collection(factory, &unpacked(factory, loader, extended)?, axes)?;
        let (family, collection) = collection(factory, &unpacked(factory, loader, latin)?, axes)?;
        let builder = factory.CreateFontFallbackBuilder()?;
        builder.AddMapping(&EXTENDED_LATIN, &[extended_family.as_ptr()], &extended, None, None, 1.0)?;
        builder.AddMappings(&factory.GetSystemFontFallback()?)?;
        Ok(FontFace { family, collection, fallback: builder.CreateFontFallback()? })
    }
}

unsafe fn unpacked(factory: &IDWriteFactory6, loader: &IDWriteInMemoryFontFileLoader, packed: &[u8]) -> Result<IDWriteFontFile> {
    unsafe {
        let stream = factory.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, packed.as_ptr().cast(), packed.len() as u32)?;
        let size = stream.GetFileSize()?;
        let (mut data, mut context) = (std::ptr::null_mut(), std::ptr::null_mut());
        stream.ReadFileFragment(&mut data, 0, size, &mut context)?;
        let file = loader.CreateInMemoryFontFileReference(factory, data, size as u32, None);
        stream.ReleaseFileFragment(context);
        file
    }
}

unsafe fn collection(factory: &IDWriteFactory6, file: &IDWriteFontFile, axes: &[DWRITE_FONT_AXIS_VALUE]) -> Result<(HSTRING, IDWriteFontCollection)> {
    unsafe {
        let builder: IDWriteFontSetBuilder1 = factory.CreateFontSetBuilder()?.cast()?;
        if axes.is_empty() {
            builder.AddFontFile(file)?;
        } else {
            builder.AddFontFaceReference2(&factory.CreateFontFaceReference(file, 0, DWRITE_FONT_SIMULATIONS_NONE, axes)?)?;
        }
        let collection: IDWriteFontCollection = factory.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)?.cast()?;
        let names = collection.GetFontFamily(0)?.GetFamilyNames()?;
        let mut name = vec![0; names.GetStringLength(0)? as usize + 1];
        names.GetString(0, &mut name)?;
        name.pop();
        Ok((HSTRING::from_wide(&name), collection))
    }
}

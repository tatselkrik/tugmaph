use super::{INVALID, LIMIT, MAX_PAGES, OCR, PageData, ReadResult, layout::Layout};
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Graphics::Imaging::*,
    Media::Ocr::OcrEngine,
    Storage::Streams::{Buffer, DataReader, DataWriter, InMemoryRandomAccessStream},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::Result as WinResult,
};

struct Apartment;
impl Apartment {
    fn open() -> ReadResult<Self> {
        // The worker owns its thread's WinRT apartment for the full decode.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| INVALID)?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

fn stream(bytes: &[u8]) -> WinResult<InMemoryRandomAccessStream> {
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s)?;
    w.WriteBytes(bytes)?;
    w.StoreAsync()?.join()?;
    w.DetachStream()?;
    s.Seek(0)?;
    Ok(s)
}

fn decode(input: &InMemoryRandomAccessStream, alternate: bool) -> WinResult<SoftwareBitmap> {
    input.Seek(0)?;
    let d = BitmapDecoder::CreateAsync(input)?.join()?;
    let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 40_000_000 {
        return Err(windows::core::Error::from(
            windows::Win32::Foundation::E_INVALIDARG,
        ));
    }
    // Give small phone screenshots more pixels for OCR, within the existing cap.
    let edge = w.max(h) as f64;
    let target = if alternate {
        1500.
    } else {
        edge.clamp(1950., 2000.)
    };
    let scale = (target / edge).min(if alternate { 1.6 } else { 2. });
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth((w as f64 * scale).max(1.) as u32)?;
    transform.SetScaledHeight((h as f64 * scale).max(1.) as u32)?;
    d.GetSoftwareBitmapTransformedAsync(
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Premultiplied,
        &transform,
        ExifOrientationMode::RespectExifOrientation,
        ColorManagementMode::DoNotColorManage,
    )?
    .join()
}

fn recognize(bitmap: &SoftwareBitmap) -> WinResult<Vec<String>> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let result = engine.RecognizeAsync(bitmap)?.join()?;
    let mut layout = Layout::new(bitmap.PixelWidth()? as f64);
    for line in result.Lines()? {
        let words = line.Words()?;
        let mut baseline = 0.;
        let mut tallest = 0.;
        for word in &words {
            let b = word.BoundingRect()?;
            if b.Height > tallest {
                tallest = b.Height;
                baseline = b.Y + b.Height * 0.5
            }
        }
        for word in words {
            let b = word.BoundingRect()?;
            layout
                .add(
                    b.X as f64,
                    baseline as f64,
                    b.Width as f64,
                    tallest as f64,
                    &word.Text()?.to_string(),
                )
                .map_err(|_| {
                    windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG)
                })?;
        }
    }
    Ok(layout.lines())
}

fn pixels(bitmap: &SoftwareBitmap) -> ReadResult<(u32, u32, Vec<u8>)> {
    let width = bitmap.PixelWidth().map_err(|_| INVALID)? as u32;
    let height = bitmap.PixelHeight().map_err(|_| INVALID)? as u32;
    if !(1..=2001).contains(&width) || !(1..=2001).contains(&height) {
        return Err(LIMIT);
    }
    let n = width * height * 4;
    let buffer = Buffer::Create(n).map_err(|_| INVALID)?;
    bitmap.CopyToBuffer(&buffer).map_err(|_| INVALID)?;
    let mut rgba = vec![0; n as usize];
    DataReader::FromBuffer(&buffer)
        .and_then(|reader| reader.ReadBytes(&mut rgba))
        .map_err(|_| INVALID)?;
    // Composite premultiplied BGRA over the white paper used by the viewer.
    for px in rgba.chunks_exact_mut(4) {
        let white = 255 - px[3];
        px.swap(0, 2);
        for v in &mut px[..3] {
            *v = v.saturating_add(white)
        }
        px[3] = 255;
    }
    Ok((width, height, rgba))
}
fn enhanced(rgba: &[u8], width: u32, height: u32) -> WinResult<Option<SoftwareBitmap>> {
    let Some(gray) = super::photo::prepare(rgba, width as usize, height as usize) else {
        return Ok(None);
    };
    let writer = DataWriter::new()?;
    writer.WriteBytes(&gray)?;
    let buffer = writer.DetachBuffer()?;
    SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Gray8,
        width as i32,
        height as i32,
    )
    .map(Some)
}
fn page(
    bitmap: SoftwareBitmap,
    lines: Vec<String>,
    ocr: bool,
    input: &InMemoryRandomAccessStream,
) -> ReadResult<PageData> {
    let (width, height, rgba) = pixels(&bitmap)?;
    let mut adjusted = false;
    let lines = if ocr {
        let prepared = enhanced(&rgba, width, height).ok().flatten();
        let improved = prepared
            .as_ref()
            .and_then(|image| recognize(image).ok())
            .filter(|text| !text.is_empty());
        adjusted = improved.is_some();
        match improved {
            Some(text) => text,
            None => recognize(&bitmap).map_err(|_| OCR)?,
        }
    } else {
        lines
    };
    // Keep disagreement across independent decoding scales conservative.
    let uncertain_email = ocr
        && lines.iter().any(|line| line.contains('@'))
        && decode(input, true)
            .ok()
            .and_then(|other| {
                if adjusted {
                    let (w, h, px) = pixels(&other).ok()?;
                    if let Some(alt) = enhanced(&px, w, h).ok()? {
                        return recognize(&alt).ok();
                    }
                }
                recognize(&other).ok()
            })
            .is_none_or(|other| super::fields::email_disagreement(&lines, &other));
    Ok(PageData {
        lines,
        width,
        height,
        rgba,
        ocr,
        uncertain_email,
    })
}
pub(super) fn image(bytes: &[u8]) -> ReadResult<PageData> {
    let _apt = Apartment::open()?;
    let input = stream(bytes).map_err(|_| INVALID)?;
    let bitmap = decode(&input, false).map_err(|_| INVALID)?;
    page(bitmap, vec![], true, &input)
}
fn render(doc: &PdfDocument, i: u32) -> WinResult<InMemoryRandomAccessStream> {
    let p = doc.GetPage(i)?;
    let size = p.Size()?;
    let opts = PdfPageRenderOptions::new()?;
    let scale = 1800. / size.Width.max(size.Height);
    opts.SetDestinationWidth((size.Width * scale).clamp(1., 1800.) as u32)?;
    opts.SetDestinationHeight((size.Height * scale).clamp(1., 1800.) as u32)?;
    let s = InMemoryRandomAccessStream::new()?;
    p.RenderWithOptionsToStreamAsync(&s, &opts)?.join()?;
    p.Close()?;
    Ok(s)
}
pub(super) fn pdf(bytes: &[u8], force_ocr: bool) -> ReadResult<Vec<PageData>> {
    let _apt = Apartment::open()?;
    let s = stream(bytes).map_err(|_| INVALID)?;
    let native = PdfDocument::LoadFromStreamAsync(&s)
        .and_then(|op| op.join())
        .map_err(|_| INVALID)?;
    let count = native.PageCount().map_err(|_| INVALID)?;
    if count == 0 || native.IsPasswordProtected().map_err(|_| INVALID)? {
        return Err(INVALID);
    }
    if count as usize > MAX_PAGES {
        return Err(LIMIT);
    }
    let text = if force_ocr {
        None
    } else {
        std::panic::catch_unwind(|| pdf_extract::Document::load_mem(bytes).ok())
            .ok()
            .flatten()
    };
    let mut pages = Vec::new();
    for i in 0..count {
        let input = render(&native, i).map_err(|_| INVALID)?;
        let bitmap = decode(&input, false).map_err(|_| INVALID)?;
        let lines = text
            .as_ref()
            .and_then(|doc| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut layout = Layout::default();
                    pdf_extract::output_doc_page(doc, &mut layout, i + 1).ok()?;
                    Some(layout.lines())
                }))
                .ok()
                .flatten()
            })
            .unwrap_or_default();
        let chars = lines
            .iter()
            .flat_map(|s| s.chars())
            .filter(|c| c.is_alphanumeric())
            .count();
        let weak = force_ocr || chars < 32 || lines.iter().any(|s| s.contains('\u{fffd}'));
        pages.push(page(bitmap, lines, weak, &input)?);
        input.Close().map_err(|_| INVALID)?;
    }
    drop(native);
    s.Close().map_err(|_| INVALID)?;
    Ok(pages)
}

use super::load::{ext, write};
use super::save::thumbnail;
use super::*;

/// Encode `ids` (or the page) in `format` at `scale`.
pub fn export_bytes(doc: &Document, ids: &[NodeId], format: ExportFormat, scale: f64) -> Result<Vec<u8>> {
    export_bytes_with(doc, ids, &ExportSetting { format, ..Default::default() }, scale)
}

/// The page area exporting `ids` with `setting` covers: what they paint (a clipping frame's own
/// area), or their boxes with "include bounding box" and for slices. Hidden layers paint nothing,
/// so they take no room next to visible ones (a hidden-only export keeps its own area).
pub fn export_area(doc: &Document, ids: &[NodeId], setting: &ExportSetting) -> Option<kition_design_geom::Rect> {
    let any_visible = ids.iter().any(|i| doc.node(*i).is_some_and(|n| n.visible));
    ids.iter()
        .filter_map(|i| {
            let node = doc.node(*i);
            let slice = node.is_some_and(|n| matches!(n.kind, NodeKind::Slice));
            if setting.include_bounding_box || slice {
                doc.world_bounds(*i)
            } else if any_visible && node.is_some_and(|n| !n.visible) {
                None
            } else {
                kition_design_render::export_bounds(doc, *i)
            }
        })
        .reduce(|a, b| a.union(b))
}

/// What an export of `ids` draws, bottom to top: the layers themselves, or (contents only off)
/// every top-level layer of their page, so whatever shows in the area is in. A slice paints nothing
/// itself: with contents only on, a slice inside a frame or group draws that frame or group, and a
/// slice anywhere else draws every top-level layer of its page.
pub fn drawn_layers(doc: &Document, ids: &[NodeId], setting: &ExportSetting) -> Vec<NodeId> {
    let Some(page) = ids.first().and_then(|i| doc.page_of(*i)).and_then(|p| doc.node(p)) else {
        return crate::cmd::edit::z_sorted(doc, ids);
    };
    if !setting.contents_only {
        return page.children.clone();
    }
    let mut own = Vec::with_capacity(ids.len());
    for &i in ids {
        if !doc.node(i).is_some_and(|n| matches!(n.kind, NodeKind::Slice)) {
            own.push(i);
            continue;
        }
        match slice_container(doc, i) {
            Some(c) => own.push(c),
            None => return page.children.clone(),
        }
    }
    own.sort_unstable();
    own.dedup();
    crate::cmd::edit::z_sorted(doc, &crate::cmd::edit::roots(doc, &own))
}

/// The frame or group a slice sits in: None on the page or in a section.
fn slice_container(doc: &Document, slice: NodeId) -> Option<NodeId> {
    let parent = doc.node(slice)?.parent?;
    doc.node(parent).is_some_and(|p| p.kind.is_frame_like() || matches!(p.kind, NodeKind::Group)).then_some(parent)
}

/// [`export_bytes`] with an export setting's format and options (its size is `scale`: see
/// [`export_scale`]): contents only, include bounding box, the SVG, PDF and Vector Drawable options.
pub fn export_bytes_with(doc: &Document, ids: &[NodeId], setting: &ExportSetting, scale: f64) -> Result<Vec<u8>> {
    export_file(doc, ids, setting, scale).map(|(bytes, _)| bytes)
}

/// What Copy as PNG puts on the clipboard: the layers together, at 2x (in the document's colour
/// profile; the clipboard wants sRGB).
pub fn copy_png(doc: &Document, ids: &[NodeId]) -> Option<kition_design_render::Pixmap> {
    let area = export_area(doc, ids, &ExportSetting::default())?;
    kition_design_render::render_area(doc, &crate::cmd::edit::z_sorted(doc, ids), area, 2.0)
}

/// The formats `file.export` writes, as `format` names them: the manifest's `exports`.
pub const EXPORT_FORMATS: [&str; 7] = ["png", "jpg", "webp", "svg", "pdf", "xml", "fig"];

/// Raster formats.
const RASTER: &[&str] = &["png", "jpg", "webp"];

/// Every format but `.fig` (which is always the whole file).
const PICTURES: &[&str] = &["png", "jpg", "webp", "svg", "pdf", "xml"];

/// The formats each parameter of `file.export` applies to: given with another format, it is
/// refused, not ignored (KitCommon CM-F3).
const APPLIES: &[(&str, &[&str])] = &[
    ("ids", PICTURES),
    ("pages", PICTURES),
    ("page", PICTURES),
    ("perObject", PICTURES),
    ("scale", RASTER),
    ("width", RASTER),
    ("height", RASTER),
    ("size", RASTER),
    ("background", RASTER),
    ("quality", &["jpg"]),
    ("contentsOnly", PICTURES),
    ("includeBoundingBox", PICTURES),
    ("svgOutlineText", &["svg"]),
    ("svgSimplifyStroke", &["svg"]),
    ("svgIdAttribute", &["svg", "xml"]),
    ("vdCompat", &["xml"]),
    ("bleed", &["pdf"]),
    ("cropMarks", &["pdf"]),
    ("bleedMarks", &["pdf"]),
    ("cmyk", &["pdf"]),
];

/// Parameters a layer's export settings decide (`exportSettings`, `assets`): refused there.
const SET_BY_SETTINGS: &[&str] = &[
    "scale",
    "width",
    "height",
    "size",
    "background",
    "quality",
    "contentsOnly",
    "includeBoundingBox",
    "svgOutlineText",
    "svgSimplifyStroke",
    "svgIdAttribute",
    "suffix",
];

/// Whether `p` gives `key` (null and an empty list give nothing).
fn given(p: &Value, key: &str) -> bool {
    match get(p, key) {
        None | Some(Value::Null) => false,
        Some(Value::Array(a)) => !a.is_empty(),
        Some(_) => true,
    }
}

/// The format `p` asks for: `format`, else the extension of `path`. None only where the layers'
/// export settings name the formats (`by_settings`).
fn export_format(cmd: &str, p: &Value, by_settings: bool) -> Result<Option<&'static str>> {
    let named = match get(p, "format") {
        None | Some(Value::Null) => string(p, "path").map(|path| ext(&path)).filter(|e| !e.is_empty() && !by_settings),
        Some(Value::String(f)) => Some(f.trim().to_lowercase()),
        Some(_) => return Err(bad(cmd, "format: png|jpg|webp|svg|pdf|xml|fig")),
    };
    match named {
        Some(f) => {
            let f = if f == "jpeg" { "jpg".to_string() } else { f };
            EXPORT_FORMATS.iter().find(|x| **x == f).copied().map(Some).ok_or_else(|| bad(cmd, "format: png|jpg|webp|svg|pdf|xml|fig"))
        }
        None if by_settings => Ok(None),
        None => Err(bad(cmd, "`format` is required: png|jpg|webp|svg|pdf|xml|fig")),
    }
}

/// Refuse what does not go with the chosen format and mode (CM-F3).
fn check_applies(cmd: &str, p: &Value, format: Option<&str>, per_object: bool, by_settings: bool) -> Result<()> {
    if format == Some("fig")
        && let Some((key, _)) = APPLIES.iter().find(|(key, _)| given(p, key))
    {
        return Err(bad(cmd, format!("`{key}` does not apply to fig: a .fig export is always the whole file")));
    }
    if by_settings {
        if let Some(key) = SET_BY_SETTINGS.iter().find(|key| given(p, key)) {
            return Err(bad(cmd, format!("`{key}` comes from each layer's export settings here: leave it out with exportSettings or assets")));
        }
    } else if let Some(f) = format {
        for (key, formats) in APPLIES {
            if given(p, key) && !formats.contains(&f) {
                return Err(bad(cmd, format!("`{key}` does not apply to {f} (it applies to {})", formats.join(", "))));
            }
        }
    }
    if !per_object && let Some(key) = ["exportSettings", "assets", "suffix", "zip"].into_iter().find(|key| given(p, key)) {
        return Err(bad(cmd, format!("`{key}` goes with perObject: true")));
    }
    if given(p, "zip") && given(p, "path") {
        return Err(bad(cmd, "`zip` is for an export without a path"));
    }
    if given(p, "page") && !given(p, "pages") {
        return Err(bad(cmd, "`page` goes with `pages`"));
    }
    if given(p, "pages") && given(p, "ids") {
        return Err(bad(cmd, "give `ids` or `pages`, not both"));
    }
    Ok(())
}

/// The top-level frames of a page that `pages` numbers ("1-3,5", "2-" to the last, "all"), in
/// reading order; hidden frames are not counted.
fn frames_by_number(cmd: &str, s: &Session, p: &Value) -> Result<Vec<NodeId>> {
    let doc = s.doc()?;
    let page = match id(p, "page") {
        Some(pg) if doc.node(pg).is_some_and(Node::is_page) => pg,
        Some(_) => return Err(bad(cmd, "`page` is not a page")),
        None => s.page()?,
    };
    let mut frames = doc.top_frames(page);
    frames.retain(|f| doc.node(*f).is_some_and(|n| n.visible));
    if frames.is_empty() {
        return Err(EngineError::Disabled(cmd.into(), "the page has no visible frames".into()));
    }
    let text = match get(p, "pages") {
        Some(Value::String(t)) => t.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Err(bad(cmd, "pages: a range such as \"1-3,5\" or \"all\"")),
    };
    let numbers = page_range(&text, frames.len())
        .ok_or_else(|| bad(cmd, format!("pages: a range such as \"1-3,5\" within the page's {} frames", frames.len())))?;
    Ok(numbers.into_iter().filter_map(|i| frames.get(i).copied()).collect())
}

/// The 0-based indices a range such as "1-3,5", "2-" or "all" names among `count` items, in the
/// order given without repeats; None when it is malformed, empty or past the end.
fn page_range(text: &str, count: usize) -> Option<Vec<usize>> {
    if text.eq_ignore_ascii_case("all") {
        return Some((0..count).collect());
    }
    let mut out = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        let (a, b) = part.split_once('-').map_or((part, part), |(a, b)| (a.trim(), b.trim()));
        let first: usize = a.parse().ok().filter(|n| *n >= 1)?;
        let last: usize = if b.is_empty() { count } else { b.parse().ok()? };
        if first > last || last > count {
            return None;
        }
        for i in first - 1..last {
            if !out.contains(&i) {
                out.push(i);
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The colour and JPEG quality `p` sets for a raster export.
fn raster_options(cmd: &str, p: &Value) -> Result<kition_design_render::RasterOptions> {
    let mut o = kition_design_render::RasterOptions::default();
    match get(p, "background") {
        None | Some(Value::Null) => {}
        Some(Value::String(t)) if t.trim().eq_ignore_ascii_case("transparent") => {}
        Some(_) => {
            o.background = Some(color(p, "background").ok_or_else(|| bad(cmd, "background: a colour such as \"#FFFFFF\", or \"transparent\""))?)
        }
    }
    match get(p, "quality") {
        None | Some(Value::Null) => {}
        Some(v) => {
            let q = v.as_u64().filter(|q| (1..=100).contains(q)).ok_or_else(|| bad(cmd, "quality: integer from 1 to 100"))?;
            o.quality = q as u8;
        }
    }
    Ok(o)
}

/// The shared size control supplies both sides. The limiting side uses the same
/// proportional scaling as a layer's fixed-width or fixed-height export setting.
fn pixel_bounds(cmd: &str, p: &Value) -> Result<Option<(f64, f64)>> {
    if !given(p, "width") && !given(p, "height") {
        return Ok(None);
    }
    if given(p, "size") || given(p, "scale") {
        return Err(bad(cmd, "choose pixel dimensions, size or scale"));
    }
    let side = |key| {
        p.get(key)
            .and_then(Value::as_f64)
            .filter(|n| n.fract() == 0.0 && (1.0..=ExportSize::MAX_PIXELS).contains(n))
            .ok_or_else(|| bad(cmd, "width and height must both be whole pixels from 1 to 16384"))
    };
    Ok(Some((side("width")?, side("height")?)))
}

fn fit_setting(doc: &Document, ids: &[NodeId], mut setting: ExportSetting, bounds: Option<(f64, f64)>) -> ExportSetting {
    if let Some((width, height)) = bounds
        && let Some(area) = export_area(doc, ids, &setting)
    {
        setting.size =
            if width * area.height() <= height * area.width() { ExportSize::Width { value: width } } else { ExportSize::Height { value: height } };
    }
    setting
}

pub(super) fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.export";
    let per_object = boolean(p, "perObject").unwrap_or(false);
    let assets = boolean(p, "assets").unwrap_or(false);
    let by_settings = per_object && (assets || boolean(p, "exportSettings").unwrap_or(false));
    let format = export_format(cmd, p, by_settings)?;
    check_applies(cmd, p, format, per_object, by_settings)?;
    if format == Some("fig") {
        return export_fig(s, p);
    }
    let chosen = if given(p, "pages") { Some(frames_by_number(cmd, s, p)?) } else { Some(targets(s, p)).filter(|t| !t.is_empty()) };
    if by_settings {
        return export_by_settings(s, p, chosen, assets, format.and_then(ExportFormat::from_ext));
    }
    let doc = s.doc()?;
    let ids = match chosen {
        Some(ids) => ids,
        None => doc.get(s.page()?)?.children.clone(),
    };
    let mut setting = export_setting(cmd, ExportSetting::default(), p)?;
    setting.format = format.and_then(ExportFormat::from_ext).ok_or_else(|| bad(cmd, "format: png|jpg|webp|svg|pdf|xml|fig"))?;
    let raster = raster_options(cmd, p)?;
    let bounds = pixel_bounds(cmd, p)?;
    if per_object {
        if size_param(cmd, p)?.is_none() && given(p, "scale") {
            let value = num_or(p, "scale", 1.0).clamp(0.01, ExportSize::MAX_SCALE);
            setting.size = ExportSize::Scale { value };
        }
        let jobs = jobs_for(ids.iter().map(|&id| (id, vec![fit_setting(doc, &[id], setting.clone(), bounds)])), doc);
        return write_jobs(cmd, doc, p, &jobs, &raster, None, None);
    }
    let setting = fit_setting(doc, &ids, setting, bounds);
    let scale = if bounds.is_some() || given(p, "size") {
        export_scale(doc, &ids, &setting)
    } else {
        num_or(p, "scale", 1.0).clamp(0.01, ExportSize::MAX_SCALE)
    };
    let format = setting.format;
    let (bytes, warnings) = export_file_with(doc, &ids, &setting, scale, &raster)?;
    let mut out = match string(p, "path") {
        Some(path) => {
            write(&path, &bytes)?;
            json!({"path": path, "bytes": bytes.len(), "format": format.ext()})
        }
        None => json!({"format": format.ext(), "data": base64::engine::general_purpose::STANDARD.encode(&bytes)}),
    };
    if format == ExportFormat::Pdf {
        out["pages"] = json!(pdf_page_count(doc, &ids, &setting));
    }
    // Android Vector Drawables say what they changed or left out (an empty list when nothing).
    if format == ExportFormat::VectorDrawable {
        out["warnings"] = json!(warnings);
    }
    Ok(out)
}

/// The whole document as a `.fig` file (experimental: only round trips through our own importer
/// are verified), with the warnings about what was left out.
pub(super) fn export_fig(s: &mut Session, p: &Value) -> Result<Value> {
    let doc = s.doc()?;
    let (bytes, warnings) = fig_bytes(doc)?;
    match string(p, "path") {
        Some(path) => {
            write(&path, &bytes)?;
            Ok(json!({"path": path, "bytes": bytes.len(), "format": "fig", "warnings": warnings}))
        }
        None => Ok(json!({"format": "fig", "data": base64::engine::general_purpose::STANDARD.encode(&bytes), "warnings": warnings})),
    }
}

/// `doc` as a `.fig` file (with a thumbnail) and the warnings about what was left out.
pub fn fig_bytes(doc: &Document) -> Result<(Vec<u8>, Vec<String>)> {
    kition_design_format::fig::export(doc, thumbnail(doc).as_deref()).map_err(|e| EngineError::Other(e.to_string()))
}

/// The scale that gives `ids` (their export area together) `setting`'s export size.
pub fn export_scale(doc: &Document, ids: &[NodeId], setting: &ExportSetting) -> f64 {
    // Size-based exports ask for bounds before encoding. Let encoding report the depth error
    // without entering a recursive bounds walk here; SVG/PDF do not use this raster scale.
    if setting.format.is_vector() && kition_design_render::check_export_depth(doc, ids).is_err() {
        return 1.0;
    }
    export_area(doc, ids, setting).map_or(1.0, |b| setting.size.scale_for(b.width(), b.height()))
}

/// `e` with the `size` ("2x", "512w", "512h" or `{by, value}`), `suffix` and `format` that `p` sets.
pub(in crate::cmd) fn export_setting(cmd: &str, mut e: ExportSetting, p: &Value) -> Result<ExportSetting> {
    if let Some(size) = size_param(cmd, p)? {
        e.size = size;
    }
    if let Some(s) = string(p, "suffix") {
        e.suffix = s.chars().filter(|c| !c.is_control()).take(200).collect();
    }
    if let Some(f) = string(p, "format") {
        e.format = ExportFormat::from_ext(&f).ok_or_else(|| bad(cmd, "format: png|jpg|svg|pdf|webp|xml"))?;
    }
    if let Some(c) = vd_compat_param(cmd, p)? {
        e.vd_compat = c;
    }
    e.print = print_param(cmd, p, e.print)?;
    for (key, slot) in [
        ("contentsOnly", &mut e.contents_only),
        ("includeBoundingBox", &mut e.include_bounding_box),
        ("svgOutlineText", &mut e.svg_outline_text),
        ("svgIdAttribute", &mut e.svg_id_attribute),
        ("svgSimplifyStroke", &mut e.svg_simplify_stroke),
    ] {
        match get(p, key) {
            None | Some(Value::Null) => {}
            Some(v) => *slot = bool_of(v).ok_or_else(|| bad(cmd, format!("{key}: true or false")))?,
        }
    }
    Ok(e)
}

/// Whether `p` sets any PDF print option.
fn has_print_param(p: &Value) -> bool {
    ["bleed", "cropMarks", "bleedMarks", "cmyk"].iter().any(|k| get(p, k).is_some_and(|v| !v.is_null()))
}

/// `base` with the PDF print options `p` sets: `bleed` (points, or a length like "3mm" or
/// "0.125in"), `cropMarks`, `bleedMarks`, `cmyk`.
pub(in crate::cmd) fn print_param(cmd: &str, p: &Value, mut base: PrintSettings) -> Result<PrintSettings> {
    match get(p, "bleed") {
        None | Some(Value::Null) => {}
        Some(v) => {
            let pt = match v {
                Value::String(s) => PrintSettings::parse_length(s),
                v => v.as_f64().filter(|n| n.is_finite() && *n >= 0.0),
            };
            base.bleed = pt
                .filter(|b| *b <= PrintSettings::MAX_BLEED)
                .ok_or_else(|| bad(cmd, "bleed: points, or a length like \"3mm\" or \"0.125in\" (up to 144 pt, 2 in)"))?;
        }
    }
    for (key, slot) in [("cropMarks", &mut base.crop_marks), ("bleedMarks", &mut base.bleed_marks), ("cmyk", &mut base.cmyk)] {
        match get(p, key) {
            None | Some(Value::Null) => {}
            Some(v) => *slot = bool_of(v).ok_or_else(|| bad(cmd, format!("{key}: true or false")))?,
        }
    }
    Ok(base)
}

/// An export size passed as `size`: "2x", "512w", "512h", a number (scale) or `{by, value}`.
fn size_param(cmd: &str, p: &Value) -> Result<Option<ExportSize>> {
    let size = match get(p, "size") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) => ExportSize::parse(s),
        Some(Value::Number(n)) => n.as_f64().and_then(|value| ExportSize::Scale { value }.checked()),
        Some(v) => serde_json::from_value::<ExportSize>(v.clone()).ok().and_then(ExportSize::checked),
    };
    size.map(Some).ok_or_else(|| bad(cmd, "size: 2x, 512w or 512h (or {by: scale|width|height, value})"))
}

/// Most files one `file.export` writes.
const MAX_EXPORT_FILES: usize = 1000;

/// Most bytes the files of one zip export add up to: the files, the archive and its base64 copy
/// are all in memory at once (in the browser too).
const MAX_ZIP_BYTES: usize = 256 << 20;

/// Keep `bytes` as zip member `name`, unless the members would pass `limit` bytes together.
pub(super) fn add_member<'a>(members: &mut Vec<(&'a str, Vec<u8>)>, name: &'a str, bytes: Vec<u8>, limit: usize) -> Result<()> {
    let total = members.iter().map(|(_, b)| b.len()).sum::<usize>().saturating_add(bytes.len());
    if total > limit {
        let mb = limit >> 20;
        return Err(bad("file.export", format!("the files would pass {mb} MB as one zip: export fewer layers at a time, or to a folder")));
    }
    members.push((name, bytes));
    Ok(())
}

/// One file of a layer export: the layer, its setting and the file name.
pub struct ExportJob {
    pub id: NodeId,
    pub setting: ExportSetting,
    pub file: String,
}

/// The files exporting `ids` with their export settings makes, with unique names (repeats get
/// " 2", " 3"…). Layers without settings make none.
pub fn export_jobs(doc: &Document, ids: &[NodeId]) -> Vec<ExportJob> {
    jobs_for(ids.iter().filter_map(|i| Some((*i, doc.node(*i)?.exports.clone()))), doc)
}

/// The files exporting each layer with the settings beside it makes (see [`export_jobs`]).
pub fn jobs_for(items: impl IntoIterator<Item = (NodeId, Vec<ExportSetting>)>, doc: &Document) -> Vec<ExportJob> {
    let mut used = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (id, settings) in items {
        let Some(n) = doc.node(id) else { continue };
        let base = export_path(&n.name);
        for e in settings {
            if out.len() >= MAX_EXPORT_FILES {
                return out;
            }
            let stem = format!("{base}{}", safe_file_name(&e.file_suffix()));
            let ext = e.format.ext();
            let file =
                (1..).map(|k| if k == 1 { format!("{stem}.{ext}") } else { format!("{stem} {k}.{ext}") }).find(|f| used.insert(f.to_lowercase()));
            if let Some(file) = file {
                out.push(ExportJob { id, setting: e, file });
            }
        }
    }
    out
}

/// The file path a layer name exports to, without extension: each `/` makes a folder; `.` and
/// `..` segments are dropped, so it stays inside the export folder.
fn export_path(name: &str) -> String {
    let parts: Vec<String> =
        name.split('/').map(|seg| safe_file_name(seg).trim().trim_end_matches('.').to_string()).filter(|seg| !seg.is_empty()).take(32).collect();
    if parts.is_empty() { "Untitled".into() } else { parts.join("/") }
}

/// Characters no file name may contain (path separators and ones file systems reject).
pub(crate) const FORBIDDEN_FILE_NAME_CHARS: &str = "/\\:*?\"<>|";

/// `name` without path separators and characters file systems reject (`/ \ : * ? " < > |` and
/// control characters become `_`); everything else is kept, up to the first 200 characters.
pub fn safe_file_name(name: &str) -> String {
    name.chars().take(200).map(|c| if c.is_control() || FORBIDDEN_FILE_NAME_CHARS.contains(c) { '_' } else { c }).collect()
}

/// Layers on `page` that have export settings (document order).
pub fn exportable_layers(doc: &Document, page: NodeId) -> Vec<NodeId> {
    doc.subtree(page).into_iter().skip(1).filter(|i| doc.node(*i).is_some_and(|n| !n.exports.is_empty())).collect()
}

/// `file.export` with `perObject` and `exportSettings` or `assets`: every layer once per export
/// setting (only those of `only`, when a format is given), or the Inspect tab's assets.
fn export_by_settings(s: &mut Session, p: &Value, chosen: Option<Vec<NodeId>>, assets: bool, only: Option<ExportFormat>) -> Result<Value> {
    let cmd = "file.export";
    let doc = s.doc()?;
    let ids = match chosen {
        Some(ids) => ids,
        None if assets => vec![s.page()?],
        None => exportable_layers(doc, s.page()?),
    };
    let mut jobs = if assets { crate::devinspect::asset_jobs(doc, &ids) } else { export_jobs(doc, &ids) };
    if let Some(f) = only {
        jobs.retain(|j| j.setting.format == f);
    }
    if jobs.is_empty() {
        return Err(EngineError::Disabled(cmd.into(), "no export settings (add one with export.add)".into()));
    }
    // Print options passed here stand in for every PDF setting's own.
    let print = has_print_param(p).then(|| print_param(cmd, p, PrintSettings::default())).transpose()?;
    // And a compatibility mode for every Android Vector Drawable.
    let compat = vd_compat_param(cmd, p)?;
    let mut r = write_jobs(cmd, doc, p, &jobs, &kition_design_render::RasterOptions::default(), print, compat)?;
    let with_settings: std::collections::BTreeSet<NodeId> = jobs.iter().map(|j| j.id).collect();
    r["skipped"] = json!(ids.len().saturating_sub(with_settings.len()));
    Ok(r)
}

/// Write each job's file: into the folder `path` names, else as base64 `data` each, or (`zip`)
/// together as one zip. `print` and `compat` stand in for each setting's own.
fn write_jobs(
    cmd: &str,
    doc: &Document,
    p: &Value,
    jobs: &[ExportJob],
    raster: &kition_design_render::RasterOptions,
    print: Option<PrintSettings>,
    compat: Option<VdCompat>,
) -> Result<Value> {
    let dir = string(p, "path");
    // The browser saves one download at a time: several files go as one zip.
    let zip = dir.is_none() && boolean(p, "zip").unwrap_or(false);
    let mut members = Vec::new();
    let mut files = Vec::with_capacity(jobs.len());
    for job in jobs {
        let setting =
            ExportSetting { print: print.unwrap_or(job.setting.print), vd_compat: compat.unwrap_or(job.setting.vd_compat), ..job.setting.clone() };
        let scale = export_scale(doc, &[job.id], &setting);
        let (bytes, warnings) = export_file_with(doc, &[job.id], &setting, scale, raster)?;
        let mut f = json!({"name": job.file, "id": job.id, "bytes": bytes.len()});
        if setting.format == ExportFormat::VectorDrawable {
            f["warnings"] = json!(warnings);
        }
        match &dir {
            Some(d) => {
                let path = std::path::Path::new(d).join(&job.file);
                // A layer name with slashes exports into folders.
                if let Some(parent) = path.parent() {
                    let _ = crate::file_access::create_dir_all(parent);
                }
                let path = path.to_string_lossy().to_string();
                write(&path, &bytes)?;
                f["path"] = json!(path);
            }
            None if zip => add_member(&mut members, job.file.as_str(), bytes, MAX_ZIP_BYTES)?,
            None => f["data"] = json!(base64::engine::general_purpose::STANDARD.encode(&bytes)),
        }
        files.push(f);
    }
    let mut r = json!({"files": files});
    if zip {
        let archive =
            kition_design_format::zip_files(members.iter().map(|(n, b)| (*n, b.as_slice()))).map_err(|e| EngineError::Other(e.to_string()))?;
        r["data"] = json!(base64::engine::general_purpose::STANDARD.encode(&archive));
    }
    if r["files"].as_array().is_some_and(Vec::is_empty) {
        return Err(EngineError::Disabled(cmd.into(), "nothing to export".into()));
    }
    Ok(r)
}

/// A PDF with one page per group of layers (an sRGB document), titled after the file; `area`
/// sizes a single page to that page area instead of the layers' bounds.
pub(super) fn pdf_bytes(doc: &Document, groups: &[Vec<NodeId>], print: &PrintSettings, area: Option<kition_design_geom::Rect>) -> Result<Vec<u8>> {
    let opts = kition_design_pdf::PdfOptions { title: Some(doc.name.clone()), print: *print, area, ..Default::default() };
    kition_design_pdf::export_groups(doc, groups, &opts).map_err(|e| EngineError::Other(e.to_string()))
}

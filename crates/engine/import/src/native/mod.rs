//! An SVG that is opened itself: read as layers, and saved as the SVG it was. The text of the file is kept.
//! A save writes what changed into it and leaves the rest as it is, character for character, so what the kit has
//! nothing like (a filter, a mask, a script, what another program notes for itself) is still there, and a design
//! nobody changed is the same file. Nothing of the kit's own goes into it.
//!
//! - [`source`]: the text and where its elements are.
//! - [`write`]: the text with what changed.
//! - [`take`]: a file read again, in the design that was kept of it.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use kition_design_kdm::{Design, DesignModel, MAX_SIDE, Size, create_kdm_state, first_page_id};
use kition_design_model::Edit;
use kition_design_model::brought::{self, NewLayer, Origin};
use kition_kit::kdm::asset::AssetRef;
use kition_kit::kdm::{ActorId, KdmState, ObjectId, Origin as By};
use kition_kit::session::BlobSource;
use kition_office_core::kurbo::Affine;

use crate::native::source::{MARK, Source};
use crate::{MOST_SVG, Of, of, svg, text_of};

pub mod source;
pub mod take;
pub mod write;

/// An SVG as it was read, for what is saved over it.
#[derive(Clone)]
pub struct SvgFile {
    source: Arc<Source>,
    /// It starts with the mark some programs put before their text.
    has_mark: bool,
    /// The design as it was read.
    opened: Arc<Design>,
    /// The element each layer of it is.
    origins: BTreeMap<ObjectId, Origin>,
    background: Option<Origin>,
    /// Where what an element holds has its coordinates on the page.
    places: HashMap<usize, Affine>,
    /// Elements that cut, but nothing of what they hold now.
    loose: Vec<usize>,
}

/// Keeps the file of a picture; none when it cannot be drawn.
pub type Keep<'a> = &'a mut dyn FnMut(&[u8]) -> Result<Option<AssetRef>, String>;

/// Whether the bytes are an SVG.
pub fn is_svg(bytes: &[u8]) -> bool {
    of(bytes) == Ok(Of::Svg)
}

/// The text of a new SVG with nothing on it.
pub fn blank(size: Size) -> String {
    let [width, height] = [size.width, size.height].map(write::short);
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\n</svg>\n")
}

/// Opens an SVG called `name` as a design with one page.
///
/// # Errors
///
/// When it is no SVG or is damaged.
pub fn open(name: &str, bytes: &[u8], actor: ActorId, keep: Keep<'_>) -> Result<(KdmState, SvgFile), String> {
    if of(bytes)? != Of::Svg {
        return Err("unsupported-format: the file is named .svg and is no SVG".to_owned());
    }
    let text = text_of(bytes)?;
    let source = Source::read(text.trim_start_matches('\u{FEFF}'))?;
    let mut read = svg::read_native(name, &source)?;
    // A page has its limits; what is on it keeps its proportions.
    let size = read.page.size;
    let scale = (MAX_SIDE / size.width.max(size.height)).min(1.0);
    if scale < 1.0 {
        read.page.layers.iter_mut().for_each(|layer| layer.scaled(scale));
        read.places.values_mut().for_each(|place| *place = Affine::scale(scale) * *place);
    }
    keep_pictures(&mut read.page.layers, keep)?;
    let mut names = Names { source: &source, origins: BTreeMap::new(), taken: HashMap::new() };
    names.give(&mut read.page.layers, "");

    let origins = names.origins;
    let mut state = create_kdm_state(name, size.width * scale, size.height * scale, actor, &By::system("open")).map_err(|error| error.to_string())?;
    let mut refused = None;
    let done = state.transact(&By::system("open"), |tx| {
        let model = DesignModel::default();
        brought::fill(&mut Edit { model: &model, tx }, &first_page_id(), &read.page).map_err(|error| {
            let message = error.to_string();
            refused = Some(message.clone());
            kition_kit::kdm::KdmError::Engine(message)
        })
    });
    done.map_err(|error| refused.unwrap_or_else(|| error.to_string()))?;
    kition_design_kdm::file::repair_once(&mut state).map_err(|error| error.to_string())?;
    state.take_changed();
    let opened: Design = Design::clone(&DesignModel::read(&state));
    let file = SvgFile {
        source: Arc::new(source),
        has_mark: text.starts_with('\u{FEFF}'),
        opened: Arc::new(opened),
        origins,
        background: read.background,
        places: read.places,
        loose: read.loose,
    };
    Ok((state, file))
}

impl SvgFile {
    /// The file with what `design` changed of it.
    ///
    /// # Errors
    ///
    /// When the design has more than the one page an SVG has, or the file would be too large to be opened again.
    pub fn save(&self, design: &Design, blobs: &dyn BlobSource) -> Result<Vec<u8>, String> {
        let text = write::write(self, design, blobs)?;
        let bytes = if self.has_mark { format!("\u{FEFF}{text}") } else { text }.into_bytes();
        if bytes.len() > MOST_SVG { Err(too_large()) } else { Ok(bytes) }
    }
}

/// Why a design is not saved as an SVG that could not be opened again.
fn too_large() -> String {
    format!(
        "too-large: the SVG would be too large to be opened again, and {} MB is the most: an SVG holds a picture again wherever it is shown. Save it as a .kdesign file, which holds each picture once",
        MOST_SVG >> 20
    )
}

/// Keeps the files of pictures; a layer whose picture cannot be drawn is left out, and stays in the file.
fn keep_pictures(layers: &mut Vec<NewLayer>, keep: Keep<'_>) -> Result<(), String> {
    let mut kept = Vec::with_capacity(layers.len());
    for mut layer in std::mem::take(layers) {
        if let Some(bytes) = layer.picture.take() {
            let Some(asset) = keep(&bytes)? else { continue };
            layer.fields.insert("asset".into(), serde_json::to_value(asset).map_err(|error| error.to_string())?);
        }
        keep_pictures(&mut layer.layers, keep)?;
        kept.push(layer);
    }
    *layers = kept;
    Ok(())
}

/// Gives each layer the same id every time the same file is read.
struct Names<'a> {
    source: &'a Source,
    origins: BTreeMap<ObjectId, Origin>,
    /// How often a name was given.
    taken: HashMap<String, usize>,
}

impl Names<'_> {
    fn give(&mut self, layers: &mut [NewLayer], holder: &str) {
        for (at, layer) in layers.iter_mut().enumerate() {
            let key = match &layer.origin {
                Some(origin) => {
                    let id = self.source.element(origin.unit).and_then(|element| element.id.as_deref()).filter(|id| !id.starts_with(MARK));
                    id.map_or_else(|| format!("text {}", self.source.of(origin.unit)), |id| format!("id {id}"))
                }
                None => format!("{holder} {at}"),
            };
            let count = self.taken.entry(key.clone()).or_default();
            *count += 1;
            let id = ObjectId::derived("svg", &format!("{count} {key}"));
            if let Some(origin) = &layer.origin {
                self.origins.insert(id.clone(), origin.clone());
            }
            self.give(&mut layer.layers, id.as_str());
            layer.id = Some(id);
        }
    }
}

//! `kition-design-kit`: the Design kit's engine (`kit.design`) on Kition Base, engine contract 2.
//!
//! A design is a KDM state (`kition-design-kdm`), its `.kdesign` file the content of that state. An SVG is
//! opened as a design too, and saved as the SVG it was (`kition_design_import::native`). A command is
//! one transaction of the state (`kition-design-model`). The same document runs in the page as
//! WebAssembly under the kit's editor (`web/`) and headless as `kition-design`.

use std::sync::{Arc, Mutex, PoisonError};

use kition_design_import::native::{self, SvgFile};
use kition_design_kdm::file::{self, FileBase};
use kition_design_kdm::{DesignModel, types};
use kition_design_model::compose::{self, Left, Step};
use kition_design_model::find::{self, Query};
use kition_design_model::params::{Params, bare, typed};
use kition_design_model::{Edit, catalogue, edit, layers, premises, read};
use kition_design_scene::{Behind, Drawing, sheet};
use kition_kit::kdm::{ActorId, KdmState, ObjectId, Origin, UndoScope, Version};
use kition_kit::outputs::Outputs;
use kition_kit::session::{Damage, KitSession, KitSessionDocument, MemoryBlobs, SavedState, history_scope};
use kition_kit::{KitCommand, KitDocument};
use serde_json::{Value, json};

mod editor;
mod files;
mod fonts;
mod pictures;
mod state;

pub use files::{EXPORTS, SANDBOXED};
pub use fonts::fonts_from_package;

/// The file extension of a design of the kit's own.
pub const EXTENSION: &str = "kdesign";
/// The commands that would give a design a second page, which an SVG has not.
const FOR_PAGES: [&str; 2] = ["page.insert", "page.adapt"];

/// The files that are opened and saved. Each is saved as what it was opened as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Design,
    Svg,
}

impl Format {
    /// The format a file has by its name.
    fn of(name: &str) -> Result<Self, String> {
        let extension = std::path::Path::new(name).extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase());
        match extension.as_deref() {
            Some(EXTENSION) => Ok(Self::Design),
            Some("svg") => Ok(Self::Svg),
            _ => Err(format!("a design is a .kdesign or an .svg file, not {name:?}")),
        }
    }
}

/// What the file of the design holds, for the next save.
#[derive(Clone)]
pub(crate) enum Base {
    /// A save of its version writes the same bytes.
    Design(Option<FileBase>),
    /// The SVG as it was opened: a save writes into it what changed since.
    Svg(Box<SvgFile>),
}

/// Whether the bytes are an SVG, which holds nothing of the kit's own.
pub fn is_svg(bytes: &[u8]) -> bool {
    native::is_svg(bytes)
}

/// What `inspect` says of the editor rather than of the design: nothing. What the editor shows and
/// has selected is the editor's own.
pub const EDITOR_STATE: &[&str] = &[];

/// The first page as pixels, one for a point.
struct Shown {
    revision: u64,
    fonts: usize,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
}

/// What the last `save` wrote, which is so once the host has stored it.
#[derive(Default)]
struct Saving {
    /// None for an SVG, whose changes are always those since it was opened.
    base: Option<Base>,
    /// The name it was saved under, where that was said.
    file_name: Option<String>,
}

/// One open design.
pub struct DesignDocument {
    session: KitSession<DesignModel>,
    /// What its file is called, without the extension: the files it is exported as are called after it. The name in
    /// the design is the one it was made with, and stays when the file is saved under another.
    file_name: String,
    /// The files of its pictures, as far as they are here.
    shelf: pictures::Shelf,
    base: Base,
    /// Taken as the base by `mark_saved`.
    saving: Mutex<Saving>,
    revision: u64,
    /// Whether the design is what its file holds.
    saved: SavedState,
    /// A picture's file came that the saved design named and lacked: the next save has more than the file.
    brought: bool,
    shown: Mutex<Option<Arc<Shown>>>,
    /// The files an export made, until they are taken.
    outputs: Outputs,
    /// What was looked for last and where it was found: the next search goes on there.
    searched: Option<Searched>,
    /// What `page.compose` and `page.adapt` left on the pages: a new design takes the place of one that is still so.
    left: Left,
}

/// Where a search stands: at a character of a text.
struct Searched {
    query: Query,
    id: ObjectId,
    start: usize,
}

/// What a file is called, without its folder and extension: a new design's name.
fn name_of(file: &str) -> String {
    let stem = std::path::Path::new(file).file_stem().map(|stem| stem.to_string_lossy().chars().take(200).collect::<String>()).unwrap_or_default();
    if stem.trim().is_empty() { "Design".to_owned() } else { stem }
}

pub(crate) fn invalid(message: impl std::fmt::Display) -> String {
    format!("invalid-params: {message}")
}

impl DesignDocument {
    fn attach(name: &str, kdm_state: KdmState, base: Base, shelf: pictures::Shelf) -> Result<Self, String> {
        let session = KitSession::from_kdm_state(kdm_state, Box::new(MemoryBlobs::default()))?;
        let saved = SavedState::opened(session.kdm_state());
        Ok(Self {
            session,
            file_name: name_of(name),
            shelf,
            base,
            saving: Mutex::default(),
            revision: 0,
            saved,
            brought: false,
            shown: Mutex::new(None),
            outputs: Outputs::default(),
            searched: None,
            left: Left::default(),
        })
    }

    /// Opens an SVG. `stored`: the design the host kept of it, which knows more of its layers than the file says; with
    /// no `bytes` it is all there is.
    fn open_svg(name: &str, bytes: &[u8], stored: Option<KdmState>) -> Result<Self, String> {
        let mut shelf = pictures::Shelf::default();
        let title = name_of(name);
        let read =
            |bytes: &[u8], shelf: &mut pictures::Shelf| native::open(&title, bytes, ActorId::random(), &mut |picture| Ok(shelf.keep(picture)?.ok()));
        let (state, file) = match stored {
            Some(stored) if bytes.is_empty() => {
                let size = DesignModel::read(&stored).pages.first().map(|page| page.size).unwrap_or_default();
                let (_, file) = read(native::blank(size).as_bytes(), &mut shelf)?;
                (stored, file)
            }
            Some(mut stored) => {
                let (state, file) = read(bytes, &mut shelf)?;
                match native::take::take(&stored, &state, &file, &shelf)? {
                    Some(taken) => {
                        let file = taken.into(&mut stored)?;
                        (stored, file)
                    }
                    None => (state, file),
                }
            }
            None => read(bytes, &mut shelf)?,
        };
        Self::attach(name, state, Base::Svg(Box::new(file)), shelf)
    }

    fn is_svg(&self) -> bool {
        matches!(self.base, Base::Svg(_))
    }

    pub fn model(&self) -> &DesignModel {
        self.session.model()
    }

    pub fn version(&self) -> Version {
        self.session.version()
    }

    /// An edit was made, by anybody but a save of the file from elsewhere.
    fn changed(&mut self, damage: &Damage) {
        if *damage != Damage::None {
            self.revision += 1;
            self.saved.changed();
        }
    }

    /// The same by an undo, a redo or a step taken back, which may bring back what the file holds.
    fn stepped(&mut self, damage: &Damage) {
        self.changed(damage);
        self.saved.stepped(self.session.kdm_state());
    }

    /// Whether anybody, the person or an agent, has a step to take back (`undo`) or to make again: the
    /// commands are enabled then.
    fn can_step(&self, undo: bool) -> bool {
        let state = self.session.kdm_state();
        [UndoScope::Person, UndoScope::Agent].into_iter().any(|scope| if undo { state.can_undo_in(scope) } else { state.can_redo_in(scope) })
    }

    /// Each command's parameters and whether it changes the design; read once, they do not change with it.
    fn known(command: &str) -> Option<&'static (Value, bool)> {
        static KNOWN: std::sync::OnceLock<std::collections::HashMap<String, (Value, bool)>> = std::sync::OnceLock::new();
        let read = || {
            catalogue::commands(true, true).into_iter().map(|command| (command.id, (command.schema.unwrap_or_default(), command.mutates))).collect()
        };
        KNOWN.get_or_init(read).get(command)
    }

    /// Runs `work` on the design, as one step of `origin`.
    fn session_edit<T>(
        &mut self,
        origin: &Origin,
        work: impl FnOnce(&DesignModel, &mut kition_kit::kdm::Tx<'_>) -> kition_kit::session::Result<T>,
    ) -> Result<(T, Damage), String> {
        Ok(self.session.execute(origin, in_pages(self.is_svg(), work))?)
    }

    /// Runs a command that changes the design, as one step of `origin`. One that adds or changes a layer
    /// says where it came to lie.
    fn edit(&mut self, command: &str, params: &Value, origin: &Origin) -> Result<Value, String> {
        let picture = if matches!(command, "image.add" | "image.set") { self.take_picture(params)? } else { None };
        if command == "image.add" && picture.is_none() {
            return Err(invalid("give the picture as one of `path`, `data` and `asset`"));
        }
        let replaces = if command == "edit.replace" { Some(Query::of(&Params::new(params)?)?) } else { None };
        let is_svg = self.is_svg();
        let from = self.searched.as_ref().filter(|last| replaces.as_ref() == Some(&last.query)).map(|last| (&last.id, last.start));
        let run = |model: &DesignModel, tx: &mut kition_kit::kdm::Tx<'_>| {
            if replaces.is_some() {
                return find::replace(&mut Edit { model, tx }, Params::new(params)?, from);
            }
            let Some(picture) = &picture else { return kition_design_model::run(model, tx, command, params) };
            let (edit, given) = (&mut Edit { model, tx }, Params::new(params)?);
            if command == "image.add" {
                layers::add_image(edit, given, &picture.asset, picture.size)
            } else {
                layers::set(edit, given, Some(kition_design_kdm::Kind::Image), Some(&picture.asset))
            }
        };
        let done = self.session.execute(origin, in_pages(is_svg, run));
        let (mut answer, damage) = match done {
            Ok(done) => done,
            Err(error) => {
                if let Some(picture) = picture.filter(|picture| picture.is_new) {
                    self.shelf.forget(&picture.asset);
                }
                return Err(error.into());
            }
        };
        self.changed(&damage);
        if damage == Damage::None && picture.is_some_and(|picture| picture.is_new) {
            // The design named the picture and lacked its file: there is something to save.
            self.revision += 1;
            self.brought = true;
        }
        if let Some(query) = replaces {
            return Ok(self.replaced(query, &answer));
        }
        if let Some(page) = answer.get("id").and_then(Value::as_str).filter(|_| command == "page.adapt").map(bare) {
            self.left.note(self.session.model(), &[page]);
        }
        let one = matches!(command, "frame.add" | "shape.add" | "text.add" | "image.add" | "code.add");
        let set = matches!(command, "frame.set" | "shape.set" | "text.set" | "image.set" | "code.set" | "layer.resize");
        let id = if one { answer.get("id").cloned() } else { params.get("id").filter(|_| set).cloned() };
        if let Some(id) = id.as_ref().and_then(Value::as_str)
            && let (Some(frame), Some(answer)) = (read::frame_of(self.model(), &bare(id)), answer.as_object_mut())
        {
            answer.insert("frame".into(), frame);
        }
        Ok(answer)
    }

    /// `edit.find`: the next match, or the one before. A longer or shorter text than last time is looked for
    /// from where that was found.
    fn find(&mut self, params: &Value) -> Result<Value, String> {
        let given = Params::new(params)?;
        let (query, backward) = (Query::of(&given)?, given.flag("backward")?.unwrap_or_default());
        let last = self.searched.as_ref();
        let again = last.is_some_and(|last| last.query == query);
        let found = find::matches(self.model(), &query);
        let shown = find::next(self.model(), &found, last.map(|last| (&last.id, last.start)), again, backward);
        if let Some(one) = shown.and_then(|at| found.get(at)) {
            self.searched = Some(Searched { query, id: one.id.clone(), start: one.start });
        }
        Ok(find::answer(&found, shown))
    }

    /// What `edit.replace` answers: how many it replaced, and the match that comes next.
    fn replaced(&mut self, query: Query, done: &Value) -> Value {
        let found = find::matches(self.model(), &query);
        let at = done.get("id").and_then(Value::as_str).map(bare).zip(done.get("start").and_then(Value::as_u64));
        let shown = at.and_then(|(id, start)| find::next(self.model(), &found, Some((&id, start as usize)), false, false));
        self.searched = shown.and_then(|at| found.get(at)).map(|one| Searched { query, id: one.id.clone(), start: one.start });
        let mut answer = find::answer(&found, shown);
        if let (Some(answer), Some(count)) = (answer.as_object_mut(), done.get("replaced")) {
            answer.insert("replaced".into(), count.clone());
        }
        answer
    }

    /// Runs a command, one of several or by itself.
    fn run(&mut self, command: &str, params: Value, origin: &Origin) -> Result<Value, String> {
        let Some((schema, mutates)) = Self::known(command) else { return Err(format!("unknown command {command}")) };
        let params = if params.is_null() { json!({}) } else { params };
        if !params.is_object() {
            return Err(invalid("params must be an object"));
        }
        // A key the command does not take is refused, not ignored (platform rule E7a).
        kition_kit::schema::refuse_unknown(command, schema, &params).map_err(invalid)?;
        match command {
            "edit.undo" | "edit.redo" => {
                let scope = history_scope(&params, origin).map_err(|error| error.to_string())?;
                let (done, damage) = if command == "edit.undo" { self.undo_in(scope)? } else { self.redo_in(scope)? };
                Ok(json!({ "done": done, "damage": damage }))
            }
            "edit.steps" => self.steps(&params, origin),
            "edit.find" => self.find(&params),
            "file.properties" => self.properties(&params, origin),
            "file.import" => self.import(&params, origin),
            "file.render" => self.render_view(&params),
            "file.export" => self.export_files(&params),
            "file.inspect" => self.structure(),
            "page.compose" => self.composed(&params, origin),
            "page.recolor" => self.recolored(&params, origin),
            "page.adapt" => {
                let mut answer = self.adapted(&params, origin)?;
                // Check the final layout after both placement and inheritance have taken effect.
                if let Some(page) = answer.get("id").and_then(Value::as_str).and_then(|id| self.model().page(&bare(id)))
                    && let Some(review) = answer.get_mut("needsReview").filter(|flag| flag.as_bool() == Some(false))
                {
                    *review = Value::Bool(kition_design_check::needs_review(self.model(), page));
                }
                Ok(answer)
            }
            _ if *mutates => self.edit(command, &params, origin),
            _ => Ok(kition_design_model::read(self.model(), command, &params)?),
        }
    }

    /// `file.inspect`: the design's structure, and which of its pictures are not there.
    fn structure(&self) -> Result<Value, String> {
        let mut design = kition_design_model::read(self.model(), "file.inspect", &json!({}))?;
        let missing = self.missing_assets();
        if let Some(design) = design.as_object_mut().filter(|_| missing != json!([])) {
            design.insert("missingImages".into(), self.layers_without_picture().into());
        }
        Ok(design)
    }

    /// `edit.steps {steps}`: several commands as one step to undo, all or none.
    fn steps(&mut self, params: &Value, origin: &Origin) -> Result<Value, String> {
        let steps = params.get("steps").and_then(Value::as_array).filter(|steps| !steps.is_empty());
        let steps = steps.ok_or_else(|| invalid("`steps` names no command"))?;
        let (count, most) = (steps.len(), catalogue::MAX_STEPS);
        if count > most {
            return Err(invalid(format!(
                "`steps` has {count} commands, and {most} is the most: split them between two calls, each of them one step to undo"
            )));
        }
        let commands: Vec<&str> = steps.iter().map(|step| step.get("command").and_then(Value::as_str).unwrap_or_default()).collect();
        let is_step = |command: &str| !catalogue::OF_THE_DOCUMENT.contains(&command) && Self::known(command).is_some_and(|(_, mutates)| *mutates);
        if let Some((at, command)) = commands.iter().enumerate().find(|(_, command)| !is_step(command)) {
            return Err(invalid(format!("`steps[{at}].command` is {command:?}, which is no step")));
        }
        let mut results: Vec<Value> = Vec::new();
        self.together(origin, |design| {
            commands.iter().zip(steps).enumerate().try_for_each(|(at, (command, step))| {
                let params = filled(step.get("params").unwrap_or(&Value::Null), &results);
                results.push(design.run(command, params, origin).map_err(|error| at_step(at, command, &error))?);
                Ok(())
            })
        })?;
        Ok(json!({ "results": results }))
    }

    /// Runs the commands that something comes to. What each answered.
    fn run_all(&mut self, steps: &[Step], origin: &Origin) -> Result<Vec<Value>, String> {
        let mut results: Vec<Value> = Vec::with_capacity(steps.len());
        for step in steps {
            results.push(self.run(step.command, filled(&step.params, &results), origin)?);
        }
        Ok(results)
    }

    /// Changes pages in a way no command does.
    fn change(&mut self, origin: &Origin, work: impl FnOnce(&mut Edit<'_, '_>) -> kition_design_model::params::Result<()>) -> Result<(), String> {
        let ((), damage) = self.session.execute(origin, |model: &DesignModel, tx: &mut kition_kit::kdm::Tx<'_>| work(&mut Edit { model, tx }))?;
        self.changed(&damage);
        Ok(())
    }

    /// `page.recolor`: the commands the colors of a look come to, as one step to undo.
    fn recolored(&mut self, params: &Value, origin: &Origin) -> Result<Value, String> {
        let steps = compose::recolor(self.model(), Params::new(params)?)?;
        // They have other colors then, and are still as they were made.
        let untouched = self.left.untouched(self.model());
        self.together(origin, |design| design.run_all(&steps, origin).map(drop))?;
        self.left.note(self.session.model(), &untouched);
        Ok(json!({}))
    }

    /// `page.adapt`: a page that was made here is arranged anew for the size, any other has its layers placed there.
    fn adapted(&mut self, params: &Value, origin: &Origin) -> Result<Value, String> {
        let Some(sized) = compose::sized(self.model(), &self.left, Params::new(params)?)? else {
            return self.edit("page.adapt", params, origin);
        };
        let mut made = None;
        self.together(origin, |design| {
            let results = design.run_all(&sized.steps, origin)?;
            let page = results.first().and_then(|page| page.get("id")).and_then(Value::as_str).map(bare).ok_or("there is no new page")?;
            design.change(origin, |edit| compose::follow(edit, &page, &sized.first))?;
            design.left.note(design.session.model(), std::slice::from_ref(&page));
            made = Some(page);
            Ok(())
        })?;
        Ok(json!({ "id": made.map(|page| typed(types::PAGE, &page)), "needsReview": sized.needs_review }))
    }

    /// `page.compose`: the commands an arrangement comes to, as one step to undo.
    fn composed(&mut self, params: &Value, origin: &Origin) -> Result<Value, String> {
        let composed = compose::compose(self.model(), &self.left, Params::new(params)?)?;
        if composed.page.is_none() && self.is_svg() {
            return Err(invalid(
                "the page has work of its own on it, which a new design would take the place of, and an SVG has no other page: delete its layers first (edit.delete), or save it as a .kdesign file",
            ));
        }
        let untouched = self.left.untouched(self.model());
        let mut on = composed.page.clone();
        self.together(origin, |design| {
            if !composed.alone.is_empty() {
                design.change(origin, |edit| edit::stand_alone(edit, &composed.alone))?;
            }
            let results = design.run_all(&composed.steps, origin)?;
            let new = || results.first().and_then(|page| page.get("id")).and_then(Value::as_str).map(bare);
            let page = on.take().or_else(new).ok_or("the design has no page")?;
            design.left.note(design.session.model(), &untouched);
            design.left.remember(design.session.model(), &page, &composed);
            for size in &composed.sizes {
                let mut size = size.clone();
                if let Some(size) = size.as_object_mut() {
                    size.insert("id".into(), json!(typed(types::PAGE, &page)));
                }
                design.run("page.adapt", size, origin)?;
            }
            on = Some(page);
            Ok(())
        })?;
        let page = on.ok_or("the design has no page")?;
        let there = self.model().page(&page).into_iter().flat_map(|page| &page.layers);
        let of = |layer: &kition_design_kdm::Layer| typed(types::LAYER, &layer.id);
        let (kept, ids): (Vec<_>, Vec<_>) = there.partition(|layer| composed.kept.contains(&layer.id));
        let mut answer = json!({ "id": typed(types::PAGE, &page), "ids": ids.into_iter().map(of).collect::<Vec<_>>() });
        if let Some(answer) = answer.as_object_mut() {
            let kept: Vec<Value> = kept.into_iter().map(of).chain(composed.alone.iter().map(|page| typed(types::PAGE, page))).collect();
            if !composed.left_out.is_empty() {
                answer.insert("leftOut".into(), json!(composed.left_out));
            }
            if !kept.is_empty() {
                answer.insert("kept".into(), json!(kept));
            }
        }
        Ok(answer)
    }

    /// Runs `work`, which is several commands, as one step to undo: all or none. Within other steps it is one with them.
    fn together(&mut self, origin: &Origin, work: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        if self.session.in_undo_group() {
            return work(self);
        }
        let scope = history_scope(&Value::Null, origin)?;
        let before = Before {
            revision: self.revision,
            depth: self.session.undo_depth(scope),
            shelf: self.shelf.clone(),
            brought: self.brought,
            left: self.left.clone(),
        };
        self.session.begin_undo_group()?;
        if let Err(refused) = work(self) {
            self.take_back(before, scope).map_err(|error| format!("{refused}; {error}"))?;
            return Err(refused);
        }
        self.session.end_undo_group();
        Ok(())
    }

    /// Ends the open group of steps and leaves nothing of it in the design.
    fn take_back(&mut self, before: Before, scope: UndoScope) -> Result<(), String> {
        self.left = before.left;
        match self.session.cancel_undo_group() {
            Ok(damage) => {
                self.stepped(&damage);
                self.shelf = before.shelf;
                self.brought = before.brought;
                // The design is what it was, and its file with it.
                self.revision = before.revision;
                return Ok(());
            }
            // It is taken back, and the design could not be read again: there is nothing to undo.
            Err(error) if !self.session.in_undo_group() => return Err(error.into()),
            Err(_) => {}
        }
        // Others have a part of the steps by now. So the steps are undone, for them too: all of them, also where
        // they went out in several parts, which are a step to undo each. A redo may bring back what they name,
        // so its files stay.
        self.session.end_undo_group();
        let mut more = self.revision != before.revision;
        while more {
            let (done, _) = self.undo_in(scope)?;
            more = done && self.session.undo_depth(scope) > before.depth;
        }
        Ok(())
    }

    /// The design is what its file holds now.
    fn is_read_again(&mut self) -> bool {
        *self.saving.get_mut().unwrap_or_else(PoisonError::into_inner) = Saving::default();
        self.saved.took_in(self.session.kdm_state(), true);
        self.brought = false;
        true
    }

    /// The first page as pixels, drawn once for each revision and each font that comes.
    fn shown(&self) -> Result<Arc<Shown>, String> {
        let fonts = kition_design_text::fonts::book().faces().len();
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(shown) = shown.as_ref().filter(|shown| shown.revision == self.revision && shown.fonts == fonts) {
            return Ok(shown.clone());
        }
        let page = self.model().pages.first().ok_or("the design has no page")?;
        let drawing = Drawing::of(&sheet(page), &self.shelf, Behind::Page)?;
        let (width, height) = drawing.pixel_size(1.0)?;
        let drawn = Arc::new(Shown { revision: self.revision, fonts, rgba: drawing.rgba(0.0, 0.0, 1.0, width, height)?, width, height });
        *shown = Some(drawn.clone());
        Ok(drawn)
    }
}

/// `work`, refused when it gives an SVG a second page.
fn in_pages<T>(
    is_svg: bool,
    work: impl FnOnce(&DesignModel, &mut kition_kit::kdm::Tx<'_>) -> kition_kit::session::Result<T>,
) -> impl FnOnce(&DesignModel, &mut kition_kit::kdm::Tx<'_>) -> kition_kit::session::Result<T> {
    move |model, tx| {
        let done = work(model, tx)?;
        if is_svg {
            one_page(tx)?;
        }
        Ok(done)
    }
}

/// Refuses a second page in an SVG.
fn one_page(tx: &kition_kit::kdm::Tx<'_>) -> kition_kit::session::Result<()> {
    if tx.list_items(&kition_design_kdm::root_id(), "pages")?.len() > 1 { Err(native::write::ONE_PAGE.into()) } else { Ok(()) }
}

/// What a gesture started from.
struct Before {
    revision: u64,
    /// How many steps there were to undo.
    depth: usize,
    shelf: pictures::Shelf,
    brought: bool,
    left: Left,
}

/// Says which of several steps was refused, after the word that says why.
fn at_step(at: usize, command: &str, error: &str) -> String {
    match error.split_once(": ") {
        Some((code, message)) if !code.contains(' ') => format!("{code}: `steps[{at}]` ({command}): {message}"),
        _ => format!("`steps[{at}]` ({command}): {error}"),
    }
}

/// The parameters that name objects. Only there `$n` stands for what a step answered: anywhere else it is a price.
const NAMES_OBJECTS: [&str; 7] = ["id", "ids", "parent", "fillSwatch", "strokeSwatch", "colorSwatch", "textStyle"];

/// `params` with the id the step number `n` answered in place of `$n`, where an object is named.
fn filled(params: &Value, results: &[Value]) -> Value {
    let answered = |value: &Value| {
        let at = value.as_str().and_then(|text| text.strip_prefix('$')?.parse::<usize>().ok());
        at.and_then(|at| results.get(at)?.get("id")).unwrap_or(value).clone()
    };
    let within = |members: &serde_json::Map<String, Value>| -> Value {
        let member = |(name, value): (&String, &Value)| {
            let value = match value {
                Value::Array(items) if NAMES_OBJECTS.contains(&name.as_str()) => items.iter().map(answered).collect(),
                // The parts of a text name brand colors.
                Value::Array(items) if name == "ranges" => items.iter().map(|item| filled(item, results)).collect(),
                value if NAMES_OBJECTS.contains(&name.as_str()) => answered(value),
                value => value.clone(),
            };
            (name.clone(), value)
        };
        Value::Object(members.iter().map(member).collect())
    };
    params.as_object().map_or_else(|| params.clone(), within)
}

impl KitDocument for DesignDocument {
    /// An object-model batch leaves a design whose rules hold, as every command does: the repair is
    /// part of the batch's own step.
    fn batch_settler(&self) -> Option<kition_kit::BatchSettler> {
        let is_svg = self.is_svg();
        Some(Box::new(move |tx| {
            kition_design_kdm::validate::repair(tx)?;
            if is_svg {
                one_page(tx)?;
            }
            Ok(())
        }))
    }

    fn batch_applied(&mut self) {
        self.changed(&Damage::Full);
    }

    /// Opens a `.kdesign` file, or an `.svg` file, which stays one. Refuses other names, and files that are
    /// not designs (`not-design: …`), damaged (`damaged: …`) or newer (`newer-version: …`).
    fn open(name: &str, bytes: &[u8]) -> Result<Self, String> {
        if Format::of(name)? == Format::Svg {
            return Self::open_svg(name, bytes, None);
        }
        let opened = file::open_file(bytes, ActorId::random())?;
        Self::attach(name, opened.kdm_state, Base::Design(Some(opened.base)), pictures::Shelf::of(opened.assets))
    }

    /// A new design named after its file, with one white page of this size.
    fn create(name: &str, width: u32, height: u32) -> Result<Self, String> {
        if Format::of(name) == Ok(Format::Svg) {
            let size = kition_design_kdm::Size { width: f64::from(width), height: f64::from(height) };
            return Self::open_svg(name, native::blank(size).as_bytes(), None);
        }
        let origin = Origin::system("create");
        let state = kition_design_kdm::create_kdm_state(&name_of(name), f64::from(width), f64::from(height), ActorId::random(), &origin)?;
        Self::attach(name, state, Base::Design(None), pictures::Shelf::default())
    }

    fn fork_file(bytes: &[u8], _format: &str) -> Result<Vec<u8>, String> {
        // It says nothing of which document it is.
        if is_svg(bytes) {
            return Ok(bytes.to_vec());
        }
        kition_kit::session::fork_embedded(bytes, kition_design_kdm::schema(), file::embedded_kdm_state, file::replace_kdm_state)
    }

    fn instantiate_format(
        bytes: &[u8],
        format: &str,
        params: &kition_kit::template::InstantiateFormatParams,
    ) -> Result<kition_kit::template::InstantiatedFormat, kition_kit::template::TemplateError> {
        if is_svg(bytes) {
            return Ok(kition_kit::template::InstantiatedFormat::unchanged(bytes, format));
        }
        kition_kit::session::instantiate_embedded(
            bytes,
            format,
            params,
            kition_design_kdm::schema(),
            file::embedded_kdm_state,
            file::replace_kdm_state,
        )
    }

    fn width(&self) -> u32 {
        self.model().pages.first().map_or(1, |page| page.size.width.round().max(1.0) as u32)
    }

    fn height(&self) -> u32 {
        self.model().pages.first().map_or(1, |page| page.size.height.round().max(1.0) as u32)
    }

    fn summary(&self) -> String {
        let pages = self.model().pages.len();
        let more = if pages > 1 { format!(", {pages} pages") } else { String::new() };
        format!("{} × {}{more}", self.width(), self.height())
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn dirty(&self) -> bool {
        self.brought || self.saved.unsaved()
    }

    fn render(&self, x: f64, y: f64, scale: f64, width: u32, height: u32) -> Result<Vec<u8>, String> {
        Ok(kition_kit::raster::render(self.shown()?.frame(), x, y, scale, width, height))
    }

    fn render_area(&self, x0: i32, y0: i32, x1: i32, y1: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
        Ok(kition_kit::raster::render_area(self.shown()?.frame(), x0, y0, x1, y1, width, height))
    }

    fn execute(&mut self, command: &str, params: Value) -> Result<Value, String> {
        self.execute_as(command, params, &Origin::person("person:local"))
    }

    fn undo_step(&self) -> Option<u64> {
        Some(self.session.undo_step(UndoScope::Person))
    }

    /// Gives up the value of a drag or a slider under the hand: the next one takes its place.
    fn take_back_step(&mut self, step: u64) -> Result<bool, String> {
        let (taken, damage) = self.session.take_back_step(UndoScope::Person, step)?;
        self.stepped(&damage);
        Ok(taken)
    }

    /// The design's structure (`file.inspect`), and whether the person has a step of their own to undo and to redo.
    fn inspect(&self) -> Result<Value, String> {
        let mut design = self.structure()?;
        if let Some(design) = design.as_object_mut() {
            design.insert("canUndo".into(), json!(self.session.can_undo()));
            design.insert("canRedo".into(), json!(self.session.can_redo()));
        }
        Ok(design)
    }

    fn commands(&self) -> Vec<KitCommand> {
        let mut commands = catalogue::commands(self.can_step(true), self.can_step(false));
        if self.is_svg() {
            commands.iter_mut().filter(|command| FOR_PAGES.contains(&command.id.as_str())).for_each(|command| command.enabled = false);
        }
        kition_kit::files::declare(&mut commands, files::FILES);
        commands
    }

    /// Asked after every change, so answered without building the command table.
    fn disabled_commands(&self) -> Vec<String> {
        let steps = [("edit.undo", true), ("edit.redo", false)].into_iter().filter(|(_, undo)| !self.can_step(*undo)).map(|(id, _)| id);
        steps.chain(FOR_PAGES.into_iter().filter(|_| self.is_svg())).map(str::to_owned).collect()
    }

    /// The design as the file it was opened as, or as the `.kdesign` file `name` names. That is its content, no
    /// history, with the pictures no host keeps for it; an SVG is the one that was opened, with what changed in it.
    /// The same design gives the same bytes.
    fn save(&self, name: Option<&str>) -> Result<Vec<u8>, String> {
        let own = if self.is_svg() { Format::Svg } else { Format::Design };
        let (bytes, base) = match (&self.base, name.map_or(Ok(own), Format::of)?) {
            (Base::Svg(file), Format::Svg) => (file.save(self.model(), &self.shelf)?, None),
            (Base::Design(_), Format::Svg) => {
                return Err("unsupported: a design is saved as a .kdesign file; file.export writes an SVG of it".to_owned());
            }
            (base, Format::Design) => {
                let base = if let Base::Design(base) = base { base.as_ref() } else { None };
                let saved = file::save_package(self.session.kdm_state(), base, &self.shelf.carried())?;
                (saved.bytes, Some(Base::Design(Some(saved.base))))
            }
        };
        *self.saving.lock().unwrap_or_else(PoisonError::into_inner) = Saving { base, file_name: name.map(name_of) };
        self.saved.gave(self.session.kdm_state());
        Ok(bytes)
    }

    fn mark_saved(&mut self) {
        let Saving { base, file_name } = std::mem::take(self.saving.get_mut().unwrap_or_else(PoisonError::into_inner));
        if let Some(base) = base {
            self.base = base;
        }
        if let Some(name) = file_name {
            self.file_name = name;
        }
        self.saved.saved(self.session.kdm_state());
        self.brought = false;
    }

    /// The bytes of the last save did not reach the file, which holds what it held before.
    fn save_dropped(&mut self) {
        *self.saving.get_mut().unwrap_or_else(PoisonError::into_inner) = Saving::default();
        self.saved.dropped();
    }

    /// `design_check`: what cannot be read, is missing or probably not meant, errors first.
    fn check(&self) -> Vec<kition_kit::diagnostics::Diagnostic> {
        kition_design_check::check(self.model(), &self.shelf)
    }

    fn export(&self, format: &str, options: &Value) -> Result<Vec<u8>, String> {
        self.export_one(format, options)
    }

    fn take_output(&mut self, id: &str, max: Option<usize>) -> Result<Vec<u8>, String> {
        self.outputs.take(id, max)
    }

    fn exports() -> Vec<&'static str> {
        EXPORTS.to_vec()
    }

    fn font_families(&self) -> Vec<kition_kit::fonts::FontUse> {
        fonts::font_families(self.model())
    }

    fn command_fonts(&self, command: &str, params: &Value) -> Vec<kition_kit::fonts::FontUse> {
        if command == "file.import" {
            return files::fonts_of_the_file(params)
                .iter()
                .flat_map(|family| [400, 700].map(|weight| fonts::font_use(family, Some(weight))))
                .collect();
        }
        if command == "page.compose" {
            let composed = Params::new(params).and_then(|given| compose::compose(self.model(), &self.left, given));
            return composed.map_or_else(
                |_| Vec::new(),
                |composed| composed.steps.iter().flat_map(|step| fonts::command_fonts(self.model(), &step.params)).collect(),
            );
        }
        fonts::command_fonts(self.model(), params)
    }

    fn add_fonts(files: Vec<kition_kit::fonts::FontFile>) -> usize {
        fonts::add_fonts(files)
    }

    fn set_font_families(families: &[kition_kit::fonts::FontFamilyEntry]) {
        fonts::set_font_families(families);
    }

    fn package_resources(&self) -> Vec<String> {
        kition_kit::resources::paths(kition_kit::resources::FONTS, fonts::package_fonts(self.model()))
    }

    /// The words of an SVG are layers as wide as they are, so they are measured when it is opened.
    fn package_resources_to_open(name: &str, bytes: &[u8]) -> Vec<String> {
        if Format::of(name) != Ok(Format::Svg) {
            return Vec::new();
        }
        kition_design_import::want_fonts(bytes);
        kition_kit::resources::paths(kition_kit::resources::FONTS, kition_design_text::fonts::book().wanted())
    }

    fn add_package_resource(path: &str, bytes: Vec<u8>) -> bool {
        kition_kit::resources::file_of(kition_kit::resources::FONTS, path).is_some_and(|file| fonts::add_package_font(file, bytes) > 0)
    }

    /// Takes a save of the file from elsewhere into the open design, as one `system` step that is in
    /// nobody's undo. A file of another design is not taken (`false`); an SVG does not say whose it is.
    fn reconcile_reread(&mut self, fresh: &Self) -> Result<bool, String> {
        if let (Base::Svg(_), Base::Svg(file)) = (&self.base, &fresh.base) {
            self.shelf.read_again(&fresh.shelf);
            let taken = native::take::take(self.session.kdm_state(), fresh.session.kdm_state(), file, &self.shelf)?;
            let Some(taken) = taken else { return Ok(false) };
            let ((), damage) = self.session.execute(&Origin::system("import"), |_, tx| taken.put(tx))?;
            self.base = Base::Svg(Box::new(taken.file(self.session.kdm_state())));
            self.changed(&damage);
            return Ok(self.is_read_again());
        }
        if fresh.session.kdm_state().doc_id() != self.session.kdm_state().doc_id() {
            return Ok(false);
        }
        let before = kition_kit::session::state(self.session.kdm_state())?;
        let after = kition_kit::session::state(fresh.session.kdm_state())?;
        if before != after {
            let schema = kition_design_kdm::schema();
            let ((), damage) =
                self.session.execute(&Origin::system("import"), |_, tx| kition_kit::session::write_state(tx, &schema, &before, &after))?;
            self.changed(&damage);
        }
        self.shelf.read_again(&fresh.shelf);
        self.base = fresh.base.clone();
        Ok(self.is_read_again())
    }

    /// What an agent's write is refused for when another changed it since the agent read the design.
    fn under(&self, command: &str, params: &Value) -> Result<Option<kition_kit::Under>, String> {
        Ok(Some(match command {
            "edit.undo" | "edit.redo" => {
                let scope = history_scope(params, &Origin::agent("agent")).map_err(|error| error.to_string())?;
                premises::under_history(self.session.kdm_state(), scope, command == "edit.undo")
            }
            _ => premises::under(self.model(), command, params),
        }))
    }

    /// Every command names what it acts on in its own parameters.
    fn set_context(&mut self, context: &kition_kit::CallContext) -> Result<(), String> {
        if context.is_empty() {
            return Ok(());
        }
        Err("a design's commands name what they act on in their own parameters (`id`, `ids`, `parent`): leave out `target`, `on` and `at`".into())
    }
}

impl Shown {
    fn frame(&self) -> kition_kit::raster::Frame<'_> {
        kition_kit::raster::Frame { rgba: &self.rgba, width: self.width, height: self.height }
    }
}

impl KitSessionDocument for DesignDocument {
    type Model = DesignModel;

    fn session(&self) -> &KitSession<DesignModel> {
        &self.session
    }

    fn session_mut(&mut self) -> &mut KitSession<DesignModel> {
        &mut self.session
    }

    fn execute_as(&mut self, command: &str, params: Value, origin: &Origin) -> Result<Value, String> {
        self.run(command, params, origin)
    }

    fn import_changes(&mut self, bytes: &[u8]) -> Result<Damage, String> {
        let damage = self.session.import_changes(bytes)?;
        self.changed(&damage);
        Ok(damage)
    }

    fn merge_changes(&mut self, bytes: &[u8], origin: &Origin) -> Result<(Option<UndoScope>, Damage), String> {
        let (scope, damage) = self.session.merge_changes(bytes, origin)?;
        self.changed(&damage);
        Ok((scope, damage))
    }

    fn restore_state(&mut self, snapshot: &[u8], origin: &Origin) -> Result<Damage, String> {
        let damage = self.session.restore_state(snapshot, origin)?;
        self.changed(&damage);
        Ok(damage)
    }

    fn undo(&mut self) -> Result<(bool, Damage), String> {
        self.undo_in(UndoScope::Person)
    }

    fn redo(&mut self) -> Result<(bool, Damage), String> {
        self.redo_in(UndoScope::Person)
    }

    fn undo_in(&mut self, scope: UndoScope) -> Result<(bool, Damage), String> {
        let (done, damage) = self.session.undo_in(scope)?;
        self.stepped(&damage);
        Ok((done, damage))
    }

    fn redo_in(&mut self, scope: UndoScope) -> Result<(bool, Damage), String> {
        let (done, damage) = self.session.redo_in(scope)?;
        self.stepped(&damage);
        Ok((done, damage))
    }
}

kition_kit::export_kit_document!(DesignDocument as "DesignDocument");
kition_kit::export_kit_session!(DesignDocument as "DesignDocument");

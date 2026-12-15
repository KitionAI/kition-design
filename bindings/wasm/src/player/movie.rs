//! Record an automatic prototype run without touching the editor's player or its history.
use std::io::Cursor;

use kition_design_doc::NodeKind;
use kition_media_assembly::{MovieWriter, RawFrames};
use serde_json::Value;

use super::{DesignDocument, Player, paint};

pub(crate) fn reject_timing(params: &Value) -> Result<(), String> {
    if params.get("fps").is_some() || params.get("duration").is_some() {
        return Err("invalid-params: duration and fps apply only to mp4".into());
    }
    Ok(())
}

fn integer(options: &Value, key: &str, default: u32, max: u32) -> Result<u32, String> {
    let Some(value) = options.get(key) else { return Ok(default) };
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=max).contains(n))
        .ok_or_else(|| format!("invalid-params: {key} must be an integer from 1 to {max}"))
}

impl Player {
    // A delay may fall between two output pictures. Fire it at its own deadline
    // so the next transition has the right progress even at a low frame rate.
    fn advance_movie(&mut self, target: f64) -> Result<(), String> {
        for _ in 0..super::MAX_FIRES {
            let screen = self.screen().ok_or("the active frame draws nothing")?;
            let Some((_, delay)) = self.next_delay(&screen.disp, screen.active().0) else { break };
            let due = self.clock + delay;
            if due >= target || due <= self.clock {
                break;
            }
            self.set_time(Some(due));
            self.tick();
        }
        self.set_time(Some(target));
        self.tick();
        Ok(())
    }
}

impl DesignDocument {
    pub(crate) fn prototype_movie(&self, params: &Value) -> Result<Vec<u8>, String> {
        let fields = params.as_object().ok_or("invalid-params: expected movie options")?;
        if let Some(name) = fields.keys().find(|key| !matches!(key.as_str(), "format" | "duration" | "fps" | "ids")) {
            return Err(format!("invalid-params: {name} does not apply to mp4"));
        }
        let duration = integer(params, "duration", 3000, 60000)?;
        let fps = integer(params, "fps", 24, 60)?;
        let count = (duration * fps).div_ceil(1000);
        let ds = self.ds()?;
        // An empty ids list is the host's whole-document export. Ignore the current selection.
        let ids = match fields.get("ids") {
            None => &[][..],
            Some(Value::Array(ids)) => ids.as_slice(),
            Some(_) => return Err("invalid-params: ids must be an array".into()),
        };
        let start = match ids {
            [] => ds
                .doc
                .node(ds.page)
                .and_then(|page| match &page.kind {
                    NodeKind::Page { flows, .. } => flows.first().map(|flow| flow.start),
                    _ => None,
                })
                .or_else(|| ds.doc.top_frames(ds.page).first().copied())
                .ok_or("MP4 needs a prototype frame")?,
            [id] if kition_design_engine::params::id_of(id).is_some() => self.player_start_frame(Some(id))?,
            _ => return Err("invalid-params: mp4 takes one starting frame in ids".into()),
        };
        let mut player = Player::new(ds.doc.clone(), start, None, 0.0);
        player.tick();
        let (width, height) = paint::pixel_size(player.screen().ok_or("the frame draws nothing")?.size, 1.0)?;
        let size = [width.next_multiple_of(2), height.next_multiple_of(2)];
        let pixels = u64::from(size[0]) * u64::from(size[1]);
        if pixels > 4_194_304 || size[0] > 4096 || size[1] > 4096 || pixels * u64::from(count) > 600_000_000 {
            return Err("reduce the frame size, duration or rate for MP4".into());
        }
        let spec = RawFrames { size, fps, count, rgba: true, quality: 18 };
        let mut output = Cursor::new(Vec::new());
        let mut writer = MovieWriter::new(&mut output, &spec, None).map_err(|e| e.to_string())?;
        let mut canvas = vec![0; pixels as usize * 4];
        for index in 0..count {
            if index > 0 {
                player.advance_movie(f64::from(index) / f64::from(fps))?;
            }
            let screen = player.screen().ok_or("the active frame draws nothing")?;
            // Fit changing screen sizes into the first viewport, without stretching.
            let scale = (f64::from(width) / screen.size.0).min(f64::from(height) / screen.size.1).min(1.0);
            let progress = player.pending.as_ref().filter(|p| p.dur > 0.0).map(|p| ((player.clock - p.from.timing.clock) / p.dur).clamp(0.0, 1.0));
            let picture = player.picture(&screen, scale, false, progress)?;
            let (w, h) = (picture.width(), picture.height());
            if w == 0 || h == 0 || w > size[0] || h > size[1] {
                return Err("the transition does not fit the movie viewport".into());
            }
            let rgba = kition_design_render::to_rgba8(&picture);
            if [w, h] == size {
                writer.push(&rgba).map_err(|e| e.to_string())?;
            } else {
                canvas.fill(0);
                let x = ((size[0] - w) / 2) as usize * 4;
                let y = ((size[1] - h) / 2) as usize;
                for (row, src) in canvas.chunks_exact_mut(size[0] as usize * 4).skip(y).zip(rgba.chunks_exact(w as usize * 4)) {
                    row.get_mut(x..x + src.len()).ok_or("invalid movie row")?.copy_from_slice(src);
                }
                writer.push(&canvas).map_err(|e| e.to_string())?;
            }
        }
        writer.finish().map_err(|e| e.to_string())?;
        Ok(output.into_inner())
    }
}

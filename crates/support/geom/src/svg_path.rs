//! SVG path data (`d`) to a [`BezPath`], the same on every platform.
//!
//! It reads what [`BezPath::from_svg`] reads and builds the same elements, but an elliptical arc is
//! turned into cubic segments with the pure-Rust `libm` functions instead of the platform's `sin`,
//! `cos`, `tan` and `atan2`, which round differently from one system to another. A path the kit
//! stores (a vector's network, the starter designs) is then the same bytes wherever it is made.
//!
//! The parser and the arc conversion follow kurbo's `svg.rs` and `arc.rs` (Copyright 2018 the
//! Kurbo Authors, MIT or Apache-2.0; its arc logic adapted from lyon).

use std::f64::consts::{FRAC_PI_2, PI};

use kurbo::{BezPath, Point, SvgParseError, Vec2};

/// Parse SVG path data. Arcs become cubic segments, within 0.1 of the ellipse.
pub fn path_from_svg(data: &str) -> Result<BezPath, SvgParseError> {
    let mut lexer = Lexer { data: data.as_bytes(), ix: 0, last_pt: Point::ORIGIN };
    let mut path = BezPath::new();
    let mut last_cmd = 0;
    let mut last_ctrl = None;
    let mut first_pt = Point::ORIGIN;
    let mut implicit_moveto = None;
    while let Some(c) = lexer.get_cmd(last_cmd) {
        if c != b'm' && c != b'M' {
            if path.elements().is_empty() {
                return Err(SvgParseError::UninitializedPath);
            }
            if let Some(pt) = implicit_moveto.take() {
                path.move_to(pt);
            }
        }
        match c {
            b'm' | b'M' => {
                implicit_moveto = None;
                let pt = lexer.get_maybe_relative(c)?;
                path.move_to(pt);
                lexer.last_pt = pt;
                first_pt = pt;
                last_ctrl = Some(pt);
                last_cmd = c - (b'M' - b'L');
            }
            b'l' | b'L' => {
                let pt = lexer.get_maybe_relative(c)?;
                path.line_to(pt);
                lexer.last_pt = pt;
                last_ctrl = Some(pt);
                last_cmd = c;
            }
            b'h' | b'H' | b'v' | b'V' => {
                let mut v = lexer.get_number()?;
                lexer.opt_comma();
                let horizontal = c == b'h' || c == b'H';
                if c.is_ascii_lowercase() {
                    v += if horizontal { lexer.last_pt.x } else { lexer.last_pt.y };
                }
                let pt = if horizontal { Point::new(v, lexer.last_pt.y) } else { Point::new(lexer.last_pt.x, v) };
                path.line_to(pt);
                lexer.last_pt = pt;
                last_ctrl = Some(pt);
                last_cmd = c;
            }
            b'q' | b'Q' | b't' | b'T' => {
                let p1 = if c == b'q' || c == b'Q' {
                    lexer.get_maybe_relative(c)?
                } else {
                    match last_ctrl {
                        Some(ctrl) => (2.0 * lexer.last_pt.to_vec2() - ctrl.to_vec2()).to_point(),
                        None => lexer.last_pt,
                    }
                };
                let p2 = lexer.get_maybe_relative(c)?;
                path.quad_to(p1, p2);
                last_ctrl = Some(p1);
                lexer.last_pt = p2;
                last_cmd = c;
            }
            b'c' | b'C' | b's' | b'S' => {
                let p1 = if c == b'c' || c == b'C' {
                    lexer.get_maybe_relative(c)?
                } else {
                    match last_ctrl {
                        Some(ctrl) => (2.0 * lexer.last_pt.to_vec2() - ctrl.to_vec2()).to_point(),
                        None => lexer.last_pt,
                    }
                };
                let p2 = lexer.get_maybe_relative(c)?;
                let p3 = lexer.get_maybe_relative(c)?;
                path.curve_to(p1, p2, p3);
                last_ctrl = Some(p2);
                lexer.last_pt = p3;
                last_cmd = c;
            }
            b'a' | b'A' => {
                let radii = lexer.get_number_pair()?;
                let x_rotation = lexer.get_number()?.to_radians();
                lexer.opt_comma();
                let large_arc = lexer.get_flag()?;
                lexer.opt_comma();
                let sweep = lexer.get_flag()?;
                lexer.opt_comma();
                let p = lexer.get_maybe_relative(c)?;
                let arc = SvgArc { from: lexer.last_pt, to: p, radii: radii.to_vec2(), x_rotation, large_arc, sweep };
                match arc.to_arc() {
                    Some(arc) => arc.append_to(&mut path, 0.1),
                    None => path.line_to(p),
                }
                last_ctrl = Some(p);
                lexer.last_pt = p;
                last_cmd = c;
            }
            b'z' | b'Z' => {
                path.close_path();
                lexer.last_pt = first_pt;
                implicit_moveto = Some(first_pt);
            }
            _ => return Err(SvgParseError::UnknownCommand(c as char)),
        }
    }
    Ok(path)
}

/// An SVG arc segment (endpoint form).
struct SvgArc {
    from: Point,
    to: Point,
    radii: Vec2,
    x_rotation: f64,
    large_arc: bool,
    sweep: bool,
}

/// An elliptical arc (centre form).
struct Arc {
    center: Point,
    radii: Vec2,
    start_angle: f64,
    sweep_angle: f64,
    x_rotation: f64,
}

fn sin_cos(a: f64) -> (f64, f64) {
    (libm::sin(a), libm::cos(a))
}

impl SvgArc {
    /// The centre form (SVG 1.1 appendix F.6.5), or `None` when the arc is a straight line.
    fn to_arc(&self) -> Option<Arc> {
        if self.radii.x.abs() <= 1e-5 || self.radii.y.abs() <= 1e-5 || self.from == self.to {
            return None;
        }
        let mut rx = self.radii.x.abs();
        let mut ry = self.radii.y.abs();
        let (sin_phi, cos_phi) = sin_cos(self.x_rotation % (2.0 * PI));
        let hd_x = (self.from.x - self.to.x) * 0.5;
        let hd_y = (self.from.y - self.to.y) * 0.5;
        let hs_x = (self.from.x + self.to.x) * 0.5;
        let hs_y = (self.from.y + self.to.y) * 0.5;
        let p = Vec2::new(cos_phi * hd_x + sin_phi * hd_y, -sin_phi * hd_x + cos_phi * hd_y);
        // Radii too small to join the end points are scaled up (F.6.6).
        let rf = p.x * p.x / (rx * rx) + p.y * p.y / (ry * ry);
        if rf > 1.0 {
            let scale = rf.sqrt();
            rx *= scale;
            ry *= scale;
        }
        let rxry = rx * ry;
        let rxpy = rx * p.y;
        let rypx = ry * p.x;
        let sum_of_sq = rxpy * rxpy + rypx * rypx;
        if sum_of_sq == 0.0 {
            return None;
        }
        let sign = if self.large_arc == self.sweep { -1.0 } else { 1.0 };
        let coe = sign * ((rxry * rxry - sum_of_sq) / sum_of_sq).abs().sqrt();
        let tcx = coe * rxpy / ry;
        let tcy = -coe * rypx / rx;
        let center = Point::new(cos_phi * tcx - sin_phi * tcy + hs_x, sin_phi * tcx + cos_phi * tcy + hs_y);
        let start_v = Vec2::new((p.x - tcx) / rx, (p.y - tcy) / ry);
        let end_v = Vec2::new((-p.x - tcx) / rx, (-p.y - tcy) / ry);
        let start_angle = libm::atan2(start_v.y, start_v.x);
        let mut sweep_angle = (libm::atan2(end_v.y, end_v.x) - start_angle) % (2.0 * PI);
        if self.sweep && sweep_angle < 0.0 {
            sweep_angle += 2.0 * PI;
        } else if !self.sweep && sweep_angle > 0.0 {
            sweep_angle -= 2.0 * PI;
        }
        Some(Arc { center, radii: Vec2::new(rx, ry), start_angle, sweep_angle, x_rotation: self.x_rotation })
    }
}

impl Arc {
    /// A point of the ellipse at `angle`, relative to its centre.
    fn sample(&self, angle: f64) -> Vec2 {
        let (s, c) = sin_cos(angle);
        let (u, v) = (self.radii.x * c, self.radii.y * s);
        let (rs, rc) = sin_cos(self.x_rotation);
        Vec2::new(u * rc - v * rs, u * rs + v * rc)
    }

    /// Cubic segments within `tolerance` of the arc, appended to `path`.
    fn append_to(&self, path: &mut BezPath, tolerance: f64) {
        let sign = self.sweep_angle.signum();
        let scaled_err = self.radii.x.max(self.radii.y) / tolerance;
        let n_err = libm::pow(1.1163 * scaled_err, 1.0 / 6.0).max(3.999_999);
        let n = (n_err * self.sweep_angle.abs() * (1.0 / (2.0 * PI))).ceil();
        let angle_step = self.sweep_angle / n;
        let arm_len = (4.0 / 3.0) * libm::tan((0.25 * angle_step).abs()) * sign;
        let mut angle0 = self.start_angle;
        let mut p0 = self.sample(angle0);
        for _ in 0..n as usize {
            let angle1 = angle0 + angle_step;
            let p1 = p0 + arm_len * self.sample(angle0 + FRAC_PI_2);
            let p3 = self.sample(angle1);
            let p2 = p3 - arm_len * self.sample(angle1 + FRAC_PI_2);
            path.curve_to(self.center + p1, self.center + p2, self.center + p3);
            angle0 = angle1;
            p0 = p3;
        }
    }
}

struct Lexer<'a> {
    data: &'a [u8],
    ix: usize,
    last_pt: Point,
}

impl Lexer<'_> {
    fn skip_ws(&mut self) {
        while let Some(&c) = self.data.get(self.ix) {
            if !(c == b' ' || c == 9 || c == 10 || c == 12 || c == 13) {
                break;
            }
            self.ix += 1;
        }
    }

    fn get_cmd(&mut self, last_cmd: u8) -> Option<u8> {
        self.skip_ws();
        let c = *self.data.get(self.ix)?;
        if c.is_ascii_alphabetic() {
            self.ix += 1;
            Some(c)
        } else if last_cmd != 0 && (c == b'-' || c == b'.' || c.is_ascii_digit()) {
            Some(last_cmd)
        } else {
            None
        }
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.ix).copied()
    }

    fn get_number(&mut self) -> Result<f64, SvgParseError> {
        self.skip_ws();
        let start = self.ix;
        match self.peek() {
            None => return Err(SvgParseError::UnexpectedEof),
            Some(b'-' | b'+') => self.ix += 1,
            Some(_) => {}
        }
        let mut digits = 0;
        let mut seen_period = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                digits += 1;
            } else if c == b'.' && !seen_period {
                seen_period = true;
            } else {
                break;
            }
            self.ix += 1;
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.ix += 1;
            if let Some(b'-' | b'+') = self.peek() {
                self.ix += 1;
            }
            if !self.peek().is_some_and(|c| c.is_ascii_digit()) {
                return Err(SvgParseError::Wrong);
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.ix += 1;
            }
        }
        if digits == 0 {
            return Err(SvgParseError::Wrong);
        }
        std::str::from_utf8(&self.data[start..self.ix]).ok().and_then(|s| s.parse().ok()).ok_or(SvgParseError::Wrong)
    }

    fn get_flag(&mut self) -> Result<bool, SvgParseError> {
        self.skip_ws();
        let c = self.peek().ok_or(SvgParseError::UnexpectedEof)?;
        self.ix += 1;
        match c {
            b'0' => Ok(false),
            b'1' => Ok(true),
            _ => Err(SvgParseError::Wrong),
        }
    }

    fn get_number_pair(&mut self) -> Result<Point, SvgParseError> {
        let x = self.get_number()?;
        self.opt_comma();
        let y = self.get_number()?;
        self.opt_comma();
        Ok(Point::new(x, y))
    }

    fn get_maybe_relative(&mut self, cmd: u8) -> Result<Point, SvgParseError> {
        let pt = self.get_number_pair()?;
        Ok(if cmd.is_ascii_lowercase() { self.last_pt + pt.to_vec2() } else { pt })
    }

    fn opt_comma(&mut self) {
        self.skip_ws();
        if self.peek() == Some(b',') {
            self.ix += 1;
        }
    }
}

#[cfg(test)]
#[path = "svg_path_tests.rs"]
mod tests;

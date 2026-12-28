//! Values of newer style sheets in the form an SVG reader knows: `light-dark(#FFF, #000)` is the light one, since a
//! design has one look, and `var(--accent, #C00)` what it says is there without the variable.

use std::borrow::Cow;

/// How long such a value may be, and how deep one may lie in another.
const LONG: usize = 2_000;
const DEEP: usize = 8;

/// What is within the brackets that are open at the start of `text`, cut at its first comma, and what follows them.
fn arguments(text: &str) -> Option<(&str, Option<&str>, &str)> {
    let (mut depth, mut comma) = (0, None);
    for (at, letter) in text.char_indices().take(LONG) {
        match letter {
            '(' => depth += 1,
            ')' if depth == 0 => {
                let (first, second) = match comma {
                    Some(comma) => (text.get(..comma)?, text.get(comma + 1..at)),
                    None => (text.get(..at)?, None),
                };
                return Some((first.trim(), second.map(str::trim), text.get(at + 1..)?));
            }
            ')' => depth -= 1,
            ',' if depth == 0 && comma.is_none() => comma = Some(at),
            '<' | '>' => return None,
            _ => {}
        }
    }
    None
}

/// The text of an SVG with such values put plainly.
pub fn plain(svg: &str) -> Cow<'_, str> {
    within(svg, 0)
}

fn within(text: &str, depth: usize) -> Cow<'_, str> {
    const LIGHT: &str = "light-dark(";
    const VARIABLE: &str = "var(--";
    if depth > DEEP || !(text.contains(LIGHT) || text.contains(VARIABLE)) {
        return Cow::Borrowed(text);
    }
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    // Where each comes next; asked anew only once it is passed.
    let (mut light, mut variable) = (rest.find(LIGHT), rest.find(VARIABLE));
    loop {
        let (at, mark, is_light) = match (light, variable) {
            (Some(light), other) if other.is_none_or(|other| light < other) => (light, LIGHT, true),
            (_, Some(variable)) => (variable, VARIABLE, false),
            _ => break,
        };
        let start = at + mark.len();
        let (before, after) = rest.split_at(start);
        let chosen = arguments(after).and_then(|(first, second, next)| Some((if is_light { first } else { second? }, next)));
        let next = match chosen {
            Some((value, next)) => {
                plain.push_str(before.strip_suffix(mark).unwrap_or(before));
                plain.push_str(&within(value, depth + 1));
                next
            }
            None => {
                plain.push_str(before);
                after
            }
        };
        let passed = rest.len() - next.len();
        rest = next;
        let ahead = |at: Option<usize>, mark: &str| at.and_then(|at| at.checked_sub(passed).or_else(|| rest.find(mark)));
        (light, variable) = (ahead(light, LIGHT), ahead(variable, VARIABLE));
    }
    plain.push_str(rest);
    Cow::Owned(plain)
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn a_color_for_light_and_dark_is_the_light_one() {
        for (given, wanted) in [
            ("fill: light-dark(#FFF, #000);", "fill: #FFF;"),
            ("fill: light-dark(rgb(1, 2, 3), rgb(4, 5, 6)); stroke: light-dark(red, blue)", "fill: rgb(1, 2, 3); stroke: red"),
            ("fill: var(--ink, light-dark(#111, #EEE))", "fill: #111"),
            ("fill: light-dark(var(--a, #123), #000) x var(--b)", "fill: #123 x var(--b)"),
            ("<text>var(a, b) 秋日</text>", "<text>var(a, b) 秋日</text>"),
            ("fill: light-dark(#FFF", "fill: light-dark(#FFF"),
        ] {
            assert_eq!(plain(given), wanted);
        }
    }

    #[test]
    fn many_that_never_end_take_no_time() {
        let long = "light-dark(var(--a, ".repeat(20_000);
        assert_eq!(plain(&long), long);
    }
}

//! PHP's `wordwrap($string, $width)` with its default break (`"\n"`) and
//! no cutting, for `NativeMailerHandler`. It stays here until
//! php2rs-compatibility-tools has `wordwrap()`; the tests check it against vectors
//! recorded from PHP 8.4.27 (`oracle/recorders/wordwrap.php`).
//!
//! Upstream: none

/// `wordwrap($text, $width)`: a space becomes a line break where the
/// line would pass `width` bytes. A word longer than `width` stays
/// whole, a space at the start of a line stays, and a line break in the
/// text starts a new line.
pub fn wordwrap(text: &[u8], width: usize) -> Vec<u8> {
    let mut wrapped = text.to_vec();
    let mut line_start = 0;
    let mut last_space: Option<usize> = None;
    for (at, &byte) in text.iter().enumerate() {
        if byte == b'\n' {
            line_start = at + 1;
            last_space = None;
        } else if byte == b' ' {
            if at - line_start >= width {
                wrapped[at] = b'\n';
                line_start = at + 1;
                last_space = None;
            } else {
                last_space = Some(at);
            }
        } else if at - line_start >= width
            && let Some(space) = last_space.take_if(|space| *space != line_start)
        {
            wrapped[space] = b'\n';
            line_start = space + 1;
        }
    }
    wrapped
}

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::{Value, json};

    use super::wordwrap;

    /// The `[text, width, wrapped]` triples PHP recorded.
    fn recorded() -> Vec<(Vec<u8>, usize, Vec<u8>)> {
        let data = include_str!("../tests/data/wordwrap.json");
        let Ok(Value::Array(triples)) = json::decode_assoc(data.as_bytes(), 512, false) else {
            return Vec::new();
        };
        triples
            .values()
            .filter_map(|triple| match triple {
                Value::Array(triple) => match (
                    triple.get(&0.into()),
                    triple.get(&1.into()),
                    triple.get(&2.into()),
                ) {
                    (
                        Some(Value::String(text)),
                        Some(Value::Int(width)),
                        Some(Value::String(wrapped)),
                    ) => Some((
                        text.as_bytes().to_vec(),
                        usize::try_from(*width).ok()?,
                        wrapped.as_bytes().to_vec(),
                    )),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn matches_the_recorded_vectors() {
        let expected = recorded();
        let actual: Vec<(Vec<u8>, usize, Vec<u8>)> = expected
            .iter()
            .map(|(text, width, _)| (text.clone(), *width, wordwrap(text, *width)))
            .collect();
        assert_eq!((90, expected), (actual.len(), actual));
    }
}

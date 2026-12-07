//! `LAYR` — the two layers' names (TASK-672).
//!
//! ▶ How the layers share the keyboard (stacked or split, each one's key and velocity range,
//! transpose and level) and which layer each source belongs to are controls
//! ([`crate::params::tuning`]), so automation and the face reach them. What a control cannot hold
//! is a layer's name — "Bass", "Lead" — which the face shows over each layer's sources.
//!
//! ```text
//! per layer (two):  length u8, UTF-8 bytes (at most MAX_NAME)
//! ```

use super::SectionError;

/// ⛔ The most bytes a layer's name may have.
pub const MAX_NAME: usize = 32;

/// ⛔ **The two layers' names**; empty is unnamed ("Layer 1", "Layer 2" on the face).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    /// Each layer's name.
    names: [String; 2],
}

impl Layers {
    /// ⛔ Names checked: at most [`MAX_NAME`] bytes each, no control characters.
    #[must_use]
    pub fn new(first: &str, second: &str) -> Option<Self> {
        let sound = |name: &str| name.len() <= MAX_NAME && !name.chars().any(char::is_control);
        (sound(first) && sound(second)).then(|| Self {
            names: [first.to_owned(), second.to_owned()],
        })
    }

    /// Layer `layer`'s name (`0` or `1`), empty when unnamed.
    #[must_use]
    pub fn name(&self, layer: usize) -> &str {
        self.names.get(layer).map_or("", String::as_str)
    }

    /// ⛔ Reads its payload whole, or refuses it.
    ///
    /// # Errors
    ///
    /// A name past its bound, not UTF-8 or with a control character; a length past the end;
    /// bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let mut at = 0;
        let mut names = [String::new(), String::new()];
        for name in &mut names {
            let length = usize::from(*bytes.get(at).ok_or(SectionError)?);
            let text = bytes.get(at + 1..at + 1 + length).ok_or(SectionError)?;
            *name = std::str::from_utf8(text)
                .map_err(|_| SectionError)?
                .to_owned();
            at += 1 + length;
        }
        if at != bytes.len() {
            return Err(SectionError);
        }
        Self::new(&names[0], &names[1]).ok_or(SectionError)
    }

    /// Its payload: nothing when both are unnamed.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        if self.names.iter().all(String::is_empty) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for name in &self.names {
            let bytes = &name.as_bytes()[..name.len().min(MAX_NAME)];
            out.push(u8::try_from(bytes.len()).unwrap_or(0));
            out.extend_from_slice(bytes);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_a_hostile_section_is_refused() {
        let layers = Layers::new("Bass", "Lead — bright").expect("sound names");
        let bytes = layers.encode();
        assert_eq!(Layers::decode(&bytes), Ok(layers.clone()));
        assert_eq!(layers.name(1), "Lead — bright");
        assert_eq!(layers.name(5), "");
        for cut in 1..bytes.len() {
            assert!(Layers::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(b'x');
        assert!(Layers::decode(&long).is_err());
        assert!(Layers::default().encode().is_empty());
        assert!(Layers::new(&"x".repeat(MAX_NAME + 1), "").is_none());
        assert!(Layers::new("tab\there", "").is_none());
        assert_eq!(Layers::decode(&[33, b'a']), Err(SectionError));
        assert_eq!(Layers::decode(&[1, 0xFF, 0]), Err(SectionError));
        assert_eq!(Layers::decode(&[1, 7, 0]), Err(SectionError));
    }
}

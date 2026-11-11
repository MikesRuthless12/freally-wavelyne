//! ⛔ **A refusal the page says in the producer's language** — one builder for every keyed
//! refusal a command answers with (MixSir's pairing, a switch too big for a room), so the shape
//! the page's `refusalText` reads is written once. ⚠ Its test is the phone's
//! (`a_refusal_is_a_key_the_page_says_in_its_language`).

/// ⛔ **A keyed refusal**: `{"key":…,"args":{…}}`, the shape `refusalText` reads. ⚠ `args` is
/// always an object, even empty — the page says a keyed refusal only when both are there.
#[must_use]
pub fn keyed(key: &str, args: &[(&str, String)]) -> String {
    let args: serde_json::Map<String, serde_json::Value> = args
        .iter()
        .map(|(name, value)| ((*name).to_owned(), serde_json::Value::from(value.clone())))
        .collect();
    serde_json::json!({ "key": key, "args": args }).to_string()
}

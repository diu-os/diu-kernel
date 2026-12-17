//! Canonical result digest — kernel invariant K-1/K-2 (D-086 / D-102 / D-112).
//!
//! RFC 8785 (JSON Canonicalization Scheme) over the result value, then SHA-256,
//! hex-encoded. This is the platform's attestation of *what was computed* — an
//! integrity statement, never a truth-about-the-world statement (K-4).
//!
//! Moved verbatim from `apps/api-gateway/src/routes/runs.rs::server_digest`
//! (D-123 stage 1). Byte-neutrality is proven by the frozen digest baselines
//! (Q-417 RM, Q-531 SEIR, Q-537 Dst): the fixtures are immutable, so any drift
//! in this function fails those gates, never the fixtures.

use sha2::{Digest, Sha256};

/// Canonicalization failed (RFC 8785 rejects the value, e.g. a non-finite float).
#[derive(Debug)]
pub struct DigestError;

impl std::fmt::Display for DigestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RFC 8785 canonicalization failed")
    }
}

impl std::error::Error for DigestError {}

/// Wire name of [`canonical_digest`] (D-130 slice 3): RFC 8785 JCS, then SHA-256, hex.
pub const DIGEST_ALGORITHM: &str = "rfc8785-jcs-sha256";

/// RFC 8785 (JCS) canonical bytes of a JSON value.
///
/// Members are ordered here, by the UTF-16 units of the bare name (§3.2.3):
/// `serde_jcs` 0.1 orders them by the quoted name, so `"a b"` came before `"a"`
/// (D-144). Numbers and strings are still written by `serde_jcs`.
pub fn canonical_json(value: &serde_json::Value) -> Result<Vec<u8>, DigestError> {
    let mut out = Vec::with_capacity(128);
    write_canonical(value, &mut out)?;
    Ok(out)
}

fn write_canonical(value: &serde_json::Value, out: &mut Vec<u8>) -> Result<(), DigestError> {
    use serde_json::Value;
    match value {
        Value::Object(members) => {
            let mut members: Vec<_> = members.iter().collect();
            members.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
            out.push(b'{');
            for (i, (name, member)) in members.into_iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                serde_jcs::to_writer(&mut *out, name).map_err(|_| DigestError)?;
                out.push(b':');
                write_canonical(member, out)?;
            }
            out.push(b'}');
        }
        Value::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_canonical(item, out)?;
            }
            out.push(b']');
        }
        scalar => serde_jcs::to_writer(&mut *out, scalar).map_err(|_| DigestError)?,
    }
    Ok(())
}

/// RFC 8785 (JCS) canonicalization of the result, then SHA-256 → hex.
pub fn canonical_digest(result: &serde_json::Value) -> Result<String, DigestError> {
    let canonical = canonical_json(result)?;
    let mut hasher = Sha256::new();
    hasher.update(&canonical);
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::{canonical_digest, canonical_json};
    use serde_json::json;

    // Key order must not matter (JCS sorts object members) — the heart of K-2.
    #[test]
    fn digest_is_key_order_independent() {
        let a = json!({ "b": 1.5, "a": [1, 2, 3] });
        let b = json!({ "a": [1, 2, 3], "b": 1.5 });
        assert_eq!(canonical_digest(&a).unwrap(), canonical_digest(&b).unwrap());
    }

    // Known-answer stability: SHA-256 over JCS bytes of a fixed value. Guards the
    // algorithm choice itself (swap JCS for plain serde_json and this fails).
    #[test]
    fn digest_known_answer() {
        let v = json!({ "params": { "K": 3.0, "r": 1.0 }, "series": [{ "t": 0.0, "n": 1.0 }] });
        let d = canonical_digest(&v).unwrap();
        assert_eq!(d.len(), 64, "SHA-256 hex length");
        // Recompute independently: JCS bytes are deterministic for this value.
        let jcs = serde_jcs::to_vec(&v).unwrap();
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(&jcs);
        assert_eq!(d, hex::encode(h.finalize()));
    }

    // RFC 8785 §3.2.3, the RFC's own example, plus the names serde_jcs 0.1 misplaced.
    #[test]
    fn members_are_ordered_by_utf16_units_of_the_bare_name() {
        let order = |v: &serde_json::Value| {
            let text = String::from_utf8(canonical_json(v).unwrap()).unwrap();
            let mut by_place: Vec<(usize, i64)> = v
                .as_object()
                .unwrap()
                .values()
                .map(|n| (text.find(&format!(":{n}")).unwrap(), n.as_i64().unwrap()))
                .collect();
            by_place.sort();
            by_place.into_iter().map(|(_, n)| n).collect::<Vec<_>>()
        };
        let rfc = json!({
            "\u{20ac}": 15, "\r": 11, "\u{fb33}": 17, "1": 12,
            "\u{1f600}": 16, "\u{80}": 13, "\u{f6}": 14
        });
        assert_eq!(order(&rfc), [11, 12, 13, 14, 15, 16, 17]);
        let prefixes = json!({ "hares!": 13, "hares_2": 14, "hares (thousands)": 12, "hares": 11 });
        assert_eq!(order(&prefixes), [11, 12, 13, 14]);
    }

    // Away from such names nothing moves: the bytes are the ones serde_jcs wrote.
    #[test]
    fn ordinary_names_keep_their_bytes() {
        let v = json!({
            "series": [{ "t": 0.0, "n": 1.5e-7, "p": -0.0 }, {}, []],
            "params": { "K": 3.0, "r": 1, "N0": 1e21, "P0": 18446744073709551615u64 },
            "note": "quote \" slash / \u{1} \u{e9} \u{1f600}", "ok": [true, false, null]
        });
        assert_eq!(canonical_json(&v).unwrap(), serde_jcs::to_vec(&v).unwrap());
    }
}

//! A strict JSON object parser. Duplicate keys are rejected, not silently replaced.
use crate::R;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Number, Value};
use std::fmt;
struct Strict(Value);
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Check)
    }
}
struct Check;
impl<'de> Visitor<'de> for Check {
    type Value = Strict;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value without duplicate object keys")
    }
    fn visit_bool<E: de::Error>(self, b: bool) -> Result<Strict, E> {
        Ok(Strict(Value::Bool(b)))
    }
    fn visit_i64<E: de::Error>(self, n: i64) -> Result<Strict, E> {
        Ok(Strict(Value::Number(n.into())))
    }
    fn visit_u64<E: de::Error>(self, n: u64) -> Result<Strict, E> {
        Ok(Strict(Value::Number(n.into())))
    }
    fn visit_f64<E: de::Error>(self, n: f64) -> Result<Strict, E> {
        Ok(Strict(Value::Number(
            Number::from_f64(n).ok_or_else(|| E::custom("nonfinite number"))?,
        )))
    }
    fn visit_str<E: de::Error>(self, s: &str) -> Result<Strict, E> {
        Ok(Strict(Value::String(s.into())))
    }
    fn visit_string<E: de::Error>(self, s: String) -> Result<Strict, E> {
        Ok(Strict(Value::String(s)))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_none<E: de::Error>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut arr = Vec::new();
        while let Some(Strict(v)) = seq.next_element::<Strict>()? {
            arr.push(v)
        }
        Ok(Strict(Value::Array(arr)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        let mut m = Map::new();
        while let Some((k, Strict(v))) = map.next_entry::<String, Strict>()? {
            if m.insert(k, v).is_some() {
                return Err(de::Error::custom("duplicate JSON key"));
            }
        }
        Ok(Strict(Value::Object(m)))
    }
}
pub fn parse(b: &[u8]) -> R<Value> {
    serde_json::from_slice::<Strict>(b)
        .map(|s| s.0)
        .map_err(|e| format!("invalid/ambiguous JSON: {e}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate() {
        assert!(parse(br#"{"a":{"x":1,"x":2}}"#).is_err());
        assert_eq!(
            parse(b"{\"x\":[-1,1.0,null,true]}").unwrap()["x"]
                .as_array()
                .unwrap()
                .len(),
            4
        )
    }
}

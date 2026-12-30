use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub mod errors;

const EN_JSON: &str = include_str!("../locales/en.json");
const ID_JSON: &str = include_str!("../locales/id.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Id,
}

impl Locale {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Id => "Bahasa Indonesia",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Id,
            Self::Id => Self::En,
        }
    }
}

pub struct I18n {
    en: HashMap<String, String>,
    id: HashMap<String, String>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::new()
    }
}

impl I18n {
    pub fn new() -> Self {
        Self {
            en: flatten_json(EN_JSON),
            id: flatten_json(ID_JSON),
        }
    }

    pub fn t<'a>(&'a self, locale: Locale, key: &'a str) -> &'a str {
        let map = match locale {
            Locale::En => &self.en,
            Locale::Id => &self.id,
        };
        map.get(key)
            .or_else(|| self.en.get(key))
            .map(|s| s.as_str())
            .unwrap_or(key)
    }

    pub fn has_key(&self, locale: Locale, key: &str) -> bool {
        match locale {
            Locale::En => self.en.contains_key(key),
            Locale::Id => self.id.contains_key(key),
        }
    }

    pub fn t_with(&self, locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
        let mut out = self.t(locale, key).to_string();
        for (k, v) in vars {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }
}

fn flatten_json(raw: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Ok(Value::Object(root)) = serde_json::from_str::<Value>(raw) {
        flatten_value("", &Value::Object(root), &mut out);
    }
    out
}

fn flatten_value(prefix: &str, val: &Value, out: &mut HashMap<String, String>) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_value(&next, v, out);
            }
        }
        Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_en_and_id_locales_and_falls_back() {
        let i18n = I18n::new();
        assert!(!i18n.en.is_empty());
        assert!(!i18n.id.is_empty());
        assert_eq!(i18n.t(Locale::En, "missing.key.xyz"), "missing.key.xyz");
        assert_eq!(
            i18n.t_with(Locale::En, "Hello {name}", &[("name", "Forge")]),
            "Hello Forge"
        );
    }

    #[test]
    fn en_and_id_have_exact_key_parity() {
        let i18n = I18n::new();
        let missing_in_id: Vec<&String> = i18n.en.keys().filter(|k| !i18n.id.contains_key(*k)).collect();
        let missing_in_en: Vec<&String> = i18n.id.keys().filter(|k| !i18n.en.contains_key(*k)).collect();
        assert!(missing_in_id.is_empty(), "Keys missing in id.json: {missing_in_id:?}");
        assert!(missing_in_en.is_empty(), "Keys missing in en.json: {missing_in_en:?}");
    }

    #[test]
    fn has_key_checks_exact_presence() {
        let i18n = I18n::new();
        assert!(i18n.has_key(Locale::En, "app.tabChanges"));
        assert!(i18n.has_key(Locale::Id, "history.colAuthor"));
        assert!(!i18n.has_key(Locale::En, "nonexistent.key"));
    }

    fn extract_placeholders(s: &str) -> Vec<String> {
        let mut vars = Vec::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                if let Some(end) = s[i + 1..].find('}') {
                    let name = &s[i + 1..i + 1 + end];
                    if !name.is_empty()
                        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        vars.push(name.to_string());
                        i += end + 2;
                        continue;
                    }
                }
            }
            i += 1;
        }
        vars.sort();
        vars.dedup();
        vars
    }

    #[test]
    fn en_and_id_placeholders_match() {
        let i18n = I18n::new();
        let mut mismatches = Vec::new();
        for (k, en_val) in &i18n.en {
            if let Some(id_val) = i18n.id.get(k) {
                let pe = extract_placeholders(en_val);
                let pi = extract_placeholders(id_val);
                if pe != pi {
                    mismatches.push(format!("{k}: en={pe:?} id={pi:?}"));
                }
            }
        }
        assert!(
            mismatches.is_empty(),
            "Placeholder mismatches between en.json and id.json:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn no_double_braces_in_locales() {
        let i18n = I18n::new();
        let mut bad = Vec::new();
        for (k, v) in &i18n.en {
            if v.contains("{{") || v.contains("}}") {
                bad.push(format!("en:{k}"));
            }
        }
        for (k, v) in &i18n.id {
            if v.contains("{{") || v.contains("}}") {
                bad.push(format!("id:{k}"));
            }
        }
        assert!(bad.is_empty(), "Double braces found in locales: {bad:?}");
    }
}

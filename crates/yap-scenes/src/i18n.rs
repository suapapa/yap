use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ko,
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        if code.trim().to_ascii_lowercase().starts_with("ko") {
            Self::Ko
        } else {
            Self::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ko => "ko",
        }
    }
}

pub struct I18n {
    lang: Language,
    en: Value,
    ko: Value,
}

impl Default for I18n {
    fn default() -> Self {
        Self::new(Language::En)
    }
}

impl I18n {
    pub fn new(lang: Language) -> Self {
        let en = serde_json::from_str(include_str!("../locales/en.json")).unwrap_or(Value::Null);
        let ko = serde_json::from_str(include_str!("../locales/ko.json")).unwrap_or(Value::Null);
        Self { lang, en, ko }
    }

    pub fn language(&self) -> Language {
        self.lang
    }

    pub fn set_language(&mut self, lang: Language) {
        self.lang = lang;
    }

    pub fn t(&self, key: &str) -> String {
        let primary = match self.lang {
            Language::En => &self.en,
            Language::Ko => &self.ko,
        };
        lookup_dotted(primary, key)
            .or_else(|| lookup_dotted(&self.en, key))
            .map(str::to_string)
            .unwrap_or_else(|| key.to_string())
    }

    pub fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut out = self.t(key);
        for (k, v) in args {
            out = out.replace(&format!("{{{{{k}}}}}"), v);
        }
        out
    }
}

fn lookup_dotted<'a>(root: &'a Value, key: &str) -> Option<&'a str> {
    let mut cur = root;
    for part in key.split('.') {
        cur = cur.get(part)?;
    }
    cur.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_english_and_korean_keys_with_fallback() {
        let en = I18n::new(Language::En);
        let ko = I18n::new(Language::Ko);
        assert_ne!(en.t("nav.home"), "nav.home");
        assert_ne!(ko.t("nav.home"), "nav.home");
        assert_eq!(en.t("nonexistent.key"), "nonexistent.key");

        for key in [
            "settings.autoDetect",
            "modelsPage.inputLanguage",
            "modelsPage.inputLanguageSearch",
            "modelsPage.inputLanguageHint",
        ] {
            assert_ne!(en.t(key), key, "Missing en key: {key}");
            assert_ne!(ko.t(key), key, "Missing ko key: {key}");
        }
    }
}

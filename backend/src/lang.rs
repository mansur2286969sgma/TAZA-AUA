use serde::{Deserialize, Serialize};

/// Interface language. Russian is the default; English is for international visitors,
/// Kazakh is the state language of Kazakhstan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ru,
    En,
    Kk,
}

impl Lang {
    /// Pick the string for this language. Kazakh falls back to Russian where no translation is given
    /// (e.g. Telegram bot texts) — every Kazakh reader of this service also reads Russian.
    pub fn pick<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Ru | Lang::Kk => ru,
            Lang::En => en,
        }
    }

    /// Pick with an explicit Kazakh translation.
    pub fn pick3<'a>(self, ru: &'a str, en: &'a str, kk: &'a str) -> &'a str {
        match self {
            Lang::Ru => ru,
            Lang::En => en,
            Lang::Kk => kk,
        }
    }
}

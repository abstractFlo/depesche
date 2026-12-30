use serde::{Deserialize, Serialize};

use crate::id::LabelId;

/// A label the user puts on messages. On the server it is an IMAP keyword, so other clients see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Label {
    pub id: LabelId,
    pub name: String,
    pub color: String,
    pub keyword: String,
}

/// An IMAP keyword is an ASCII atom: umlauts are spelled out, anything else becomes an underscore.
pub fn keyword_for(name: &str) -> String {
    let mut keyword = String::new();
    for c in name.trim().chars() {
        match c {
            'ä' => keyword.push_str("ae"),
            'ö' => keyword.push_str("oe"),
            'ü' => keyword.push_str("ue"),
            'Ä' => keyword.push_str("Ae"),
            'Ö' => keyword.push_str("Oe"),
            'Ü' => keyword.push_str("Ue"),
            'ß' => keyword.push_str("ss"),
            c if c.is_ascii_alphanumeric() || c == '-' => keyword.push(c),
            _ => keyword.push('_'),
        }
    }
    keyword
}

#[cfg(test)]
mod tests {
    #[test]
    fn keywords_are_atoms() {
        assert_eq!(super::keyword_for(" Büro (wichtig) "), "Buero__wichtig_");
    }
}

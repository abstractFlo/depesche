use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct EmailAddress {
    pub name: Option<String>,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not an e-mail address")]
pub struct InvalidAddress(pub String);

impl EmailAddress {
    pub fn new(name: Option<&str>, address: &str) -> Self {
        let name = name.map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned);
        Self { name, address: address.trim().to_owned() }
    }

    /// Reads what people type and paste: `anna@example.org` or `Anna Beispiel <anna@example.org>`.
    pub fn parse(text: &str) -> Result<Self, InvalidAddress> {
        let text = text.trim();
        let parsed = match text.strip_suffix('>').and_then(|rest| rest.rsplit_once('<')) {
            Some((name, address)) => Self::new(Some(name.trim().trim_matches('"')), address),
            None => Self::new(None, text),
        };
        if is_plausible(&parsed.address) { Ok(parsed) } else { Err(InvalidAddress(text.to_owned())) }
    }

    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.address)
    }

    pub fn is_same_mailbox(&self, other: &str) -> bool {
        self.address.eq_ignore_ascii_case(other)
    }
}

impl std::fmt::Display for EmailAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.name {
            Some(name) => write!(f, "{name} <{}>", self.address),
            None => f.write_str(&self.address),
        }
    }
}

fn is_plausible(address: &str) -> bool {
    let Some((local, domain)) = address.rsplit_once('@') else { return false };
    let clean = |part: &str| !part.is_empty() && !part.chars().any(|c| c.is_whitespace() || c.is_control() || "<>,;".contains(c));
    clean(local) && clean(domain) && !domain.starts_with('.') && !domain.ends_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_and_named_addresses() {
        assert_eq!(EmailAddress::parse(" anna@example.org ").unwrap(), EmailAddress::new(None, "anna@example.org"));
        assert_eq!(EmailAddress::parse("\"Beispiel, Anna\" <anna@example.org>").unwrap(), EmailAddress::new(Some("Beispiel, Anna"), "anna@example.org"));
    }

    #[test]
    fn refuses_what_cannot_be_an_address() {
        for text in ["", "anna", "anna@", "@example.org", "an na@example.org", "anna@example.org\r\nBcc: x@example.org"] {
            assert!(EmailAddress::parse(text).is_err(), "{text:?}");
        }
    }
}

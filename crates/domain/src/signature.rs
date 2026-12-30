use serde::{Deserialize, Serialize};

use crate::id::SignatureId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Signature {
    pub id: SignatureId,
    pub name: String,
    pub html: String,
}

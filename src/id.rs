use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Id(uuid::Uuid);

impl Default for Id {
    fn default() -> Self {
        Self(Default::default())
    }
}

impl Id {
    pub fn new() -> Self {
        Id(uuid::Uuid::new_v4())
    }
}

impl From<String> for Id {
    fn from(s: String) -> Self {
        Id(uuid::Uuid::parse_str(&s).expect("Invalid UUID string"))
    }
}

impl From<&str> for Id {
    fn from(s: &str) -> Self {
        Id(uuid::Uuid::parse_str(s).expect("Invalid UUID string"))
    }
}

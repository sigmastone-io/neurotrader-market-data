use std::{fmt::Display, str::FromStr};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Id(uuid::Uuid);

impl FromStr for Id {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, uuid::Error> {
        Ok(Id(uuid::Uuid::parse_str(s)?))
    }
}

impl Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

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

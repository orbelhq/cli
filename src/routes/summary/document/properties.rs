use std::fmt;

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};

use super::Schema;

/// In the order of the code, which a map would lose.
#[derive(Default)]
pub(crate) struct Properties(pub(crate) Vec<Property>);

pub(crate) struct Property {
    pub(crate) name: String,
    pub(crate) schema: Schema,
}

impl<'de> Deserialize<'de> for Properties {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(PropertiesVisitor)
    }
}

struct PropertiesVisitor;

impl<'de> Visitor<'de> for PropertiesVisitor {
    type Value = Properties;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the properties of a schema")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Properties, A::Error> {
        let mut properties = Vec::new();

        while let Some((name, schema)) = map.next_entry()? {
            properties.push(Property { name, schema });
        }

        Ok(Properties(properties))
    }
}

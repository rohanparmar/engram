//! Allocation-bounded streaming preflight before typed collection allocation.
use std::collections::BTreeSet;
use std::fmt;

use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};

use super::{Error, NativeTreeLimits};

pub(super) struct Preflight {
    limits: NativeTreeLimits,
    nodes: usize,
    tree_nodes: usize,
    limited: bool,
}
impl Preflight {
    pub fn new(limits: NativeTreeLimits) -> Result<Self, Error> {
        if limits.max_document_bytes == 0
            || limits.max_json_nodes == 0
            || limits.max_json_depth == 0
            || limits.max_leaves == 0
            || limits.max_tree_nodes == 0
            || limits.max_member_bytes == 0
            || limits.max_selected_bytes == 0
            || limits.max_leaf_bytes == 0
        {
            return Err(Error::ResourceLimit);
        }
        Ok(Self {
            limits,
            nodes: 0,
            tree_nodes: 0,
            limited: false,
        })
    }
    pub fn check(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.is_empty() || bytes.len() > self.limits.max_document_bytes {
            return Err(Error::ResourceLimit);
        }
        let mut decoder = serde_json::Deserializer::from_slice(bytes);
        let result = Seed {
            budget: self,
            depth: 1,
            array: Array::Other,
        }
        .deserialize(&mut decoder)
        .and_then(|()| decoder.end());
        result.map_err(|_| {
            if self.limited {
                Error::ResourceLimit
            } else {
                Error::InvalidJson
            }
        })
    }
    fn charge<E: de::Error>(&mut self, depth: usize) -> Result<(), E> {
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > self.limits.max_json_nodes || depth > self.limits.max_json_depth.min(64) {
            self.limited = true;
            return Err(E::custom("resource limit"));
        }
        Ok(())
    }
}
#[derive(Clone, Copy)]
enum Array {
    Other,
    Leaves,
    Parents,
    Levels,
    Nodes,
}
struct Seed<'a> {
    budget: &'a mut Preflight,
    depth: usize,
    array: Array,
}
impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = ();
    fn deserialize<D: de::Deserializer<'de>>(self, decoder: D) -> Result<(), D::Error> {
        self.budget.charge(self.depth)?;
        decoder.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Seed<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded JSON")
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        Err(E::custom("unsigned integer required"))
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        Err(E::custom("integer required"))
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<(), A::Error> {
        let limit = match self.array {
            Array::Leaves => self.budget.limits.max_leaves.min(1_000_000),
            Array::Parents => self.budget.limits.max_parent_digests.min(1024),
            Array::Levels => 21,
            Array::Nodes => self.budget.limits.max_tree_nodes,
            Array::Other => self.budget.limits.max_json_nodes,
        };
        let child = if matches!(self.array, Array::Levels) {
            Array::Nodes
        } else {
            Array::Other
        };
        let mut count = 0usize;
        while sequence
            .next_element_seed(Seed {
                budget: self.budget,
                depth: self.depth + 1,
                array: child,
            })?
            .is_some()
        {
            count += 1;
            if matches!(self.array, Array::Nodes) {
                self.budget.tree_nodes = self.budget.tree_nodes.saturating_add(1);
            }
            if count > limit || self.budget.tree_nodes > self.budget.limits.max_tree_nodes {
                self.budget.limited = true;
                return Err(de::Error::custom("resource limit"));
            }
        }
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            self.budget.charge(self.depth + 1)?;
            let array = match key.as_str() {
                "leaves" | "leaf_bindings" => Array::Leaves,
                "parent_sha256" => Array::Parents,
                "levels" => Array::Levels,
                _ => Array::Other,
            };
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate key"));
            }
            map.next_value_seed(Seed {
                budget: self.budget,
                depth: self.depth + 1,
                array,
            })?;
        }
        Ok(())
    }
}

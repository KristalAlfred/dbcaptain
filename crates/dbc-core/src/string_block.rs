use std::collections::HashMap;

use crate::{DbcError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringBlock {
    data: Vec<u8>,
}

impl StringBlock {
    pub fn from_bytes(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Resolve a byte offset to a null-terminated UTF-8 string.
    pub fn get(&self, offset: u32) -> Result<&str> {
        let start = offset as usize;
        if start >= self.data.len() {
            return Err(DbcError::InvalidStringOffset {
                offset,
                block_size: self.data.len(),
            });
        }

        let end = self.data[start..]
            .iter()
            .position(|&b| b == 0)
            .map(|pos| start + pos)
            .unwrap_or(self.data.len());

        std::str::from_utf8(&self.data[start..end]).map_err(|_| DbcError::InvalidStringOffset {
            offset,
            block_size: self.data.len(),
        })
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.data.clone()
    }
}

#[derive(Debug)]
pub struct StringBlockBuilder {
    data: Vec<u8>,
    index: HashMap<String, u32>,
}

impl StringBlockBuilder {
    pub fn new() -> Self {
        let mut builder = Self {
            data: Vec::new(),
            index: HashMap::new(),
        };
        // Offset 0 is always an empty string
        builder.data.push(0);
        builder.index.insert(String::new(), 0);
        builder
    }

    /// Insert a string and return its offset. Deduplicates identical strings.
    pub fn insert(&mut self, s: &str) -> u32 {
        if let Some(&offset) = self.index.get(s) {
            return offset;
        }

        let offset = self.data.len() as u32;
        self.data.extend_from_slice(s.as_bytes());
        self.data.push(0);
        self.index.insert(s.to_owned(), offset);
        offset
    }

    pub fn finish(self) -> StringBlock {
        StringBlock { data: self.data }
    }
}

impl Default for StringBlockBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_string_at_offset_zero() {
        let block = StringBlockBuilder::new().finish();
        assert_eq!(block.get(0).unwrap(), "");
    }

    #[test]
    fn lookup_inserted_strings() {
        let mut builder = StringBlockBuilder::new();
        let off_hello = builder.insert("hello");
        let off_world = builder.insert("world");
        let block = builder.finish();

        assert_eq!(block.get(off_hello).unwrap(), "hello");
        assert_eq!(block.get(off_world).unwrap(), "world");
    }

    #[test]
    fn deduplicates_identical_strings() {
        let mut builder = StringBlockBuilder::new();
        let off1 = builder.insert("test");
        let off2 = builder.insert("test");
        assert_eq!(off1, off2);
    }

    #[test]
    fn empty_string_deduplicates_with_offset_zero() {
        let mut builder = StringBlockBuilder::new();
        let off = builder.insert("");
        assert_eq!(off, 0);
    }

    #[test]
    fn out_of_bounds_offset() {
        let block = StringBlock::from_bytes(vec![0]);
        let err = block.get(5).unwrap_err();
        assert!(matches!(err, DbcError::InvalidStringOffset { .. }));
    }

    #[test]
    fn from_raw_bytes() {
        // "\0hello\0world\0"
        let data = b"\0hello\0world\0".to_vec();
        let block = StringBlock::from_bytes(data);
        assert_eq!(block.get(0).unwrap(), "");
        assert_eq!(block.get(1).unwrap(), "hello");
        assert_eq!(block.get(7).unwrap(), "world");
    }
}

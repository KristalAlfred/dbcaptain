use crate::{DbcError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    fields: Vec<u32>,
}

impl Record {
    pub fn new(fields: Vec<u32>) -> Self {
        Self { fields }
    }

    pub fn id(&self) -> u32 {
        self.fields[0]
    }

    pub fn get(&self, index: usize) -> Option<u32> {
        self.fields.get(index).copied()
    }

    pub fn fields(&self) -> &[u32] {
        &self.fields
    }

    pub fn fields_mut(&mut self) -> &mut [u32] {
        &mut self.fields
    }

    /// Parse a single record from raw bytes.
    pub fn from_raw_bytes(bytes: &[u8], field_count: usize) -> Result<Self> {
        let expected = field_count * 4;
        if bytes.len() < expected {
            return Err(DbcError::UnexpectedEof);
        }

        let fields = (0..field_count)
            .map(|i| {
                let offset = i * 4;
                u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
            })
            .collect();

        Ok(Self { fields })
    }

    /// Serialize this record to bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.fields.len() * 4);
        for &field in &self.fields {
            buf.extend_from_slice(&field.to_le_bytes());
        }
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_bytes() {
        let record = Record::new(vec![1, 2, 3, 4]);
        let bytes = record.to_bytes();
        let parsed = Record::from_raw_bytes(&bytes, 4).unwrap();
        assert_eq!(record, parsed);
    }

    #[test]
    fn id_is_first_field() {
        let record = Record::new(vec![42, 100, 200]);
        assert_eq!(record.id(), 42);
    }

    #[test]
    fn get_field() {
        let record = Record::new(vec![1, 2, 3]);
        assert_eq!(record.get(0), Some(1));
        assert_eq!(record.get(2), Some(3));
        assert_eq!(record.get(5), None);
    }

    #[test]
    fn reject_truncated_bytes() {
        let bytes = [0u8; 6];
        let err = Record::from_raw_bytes(&bytes, 4).unwrap_err();
        assert!(matches!(err, DbcError::UnexpectedEof));
    }
}

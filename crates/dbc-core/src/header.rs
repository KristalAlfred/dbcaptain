use crate::{DbcError, Result};

const MAGIC: &[u8; 4] = b"WDBC";
const HEADER_SIZE: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbcHeader {
    pub record_count: u32,
    pub field_count: u32,
    pub record_size: u32,
    pub string_block_size: u32,
}

impl DbcHeader {
    /// Parse a DBC header from the first 20 bytes of the input.
    pub fn read(data: &[u8]) -> Result<Self> {
        if data.len() < HEADER_SIZE {
            return Err(DbcError::UnexpectedEof);
        }

        if &data[0..4] != MAGIC {
            return Err(DbcError::InvalidMagic);
        }

        let record_count = u32::from_le_bytes(data[4..8].try_into().unwrap());
        let field_count = u32::from_le_bytes(data[8..12].try_into().unwrap());
        let record_size = u32::from_le_bytes(data[12..16].try_into().unwrap());
        let string_block_size = u32::from_le_bytes(data[16..20].try_into().unwrap());

        if record_size != field_count * 4 {
            return Err(DbcError::InvalidRecordSize {
                field_count,
                record_size,
            });
        }

        Ok(Self {
            record_count,
            field_count,
            record_size,
            string_block_size,
        })
    }

    /// Serialize the header to 20 bytes.
    pub fn write(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(HEADER_SIZE);
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&self.record_count.to_le_bytes());
        buf.extend_from_slice(&self.field_count.to_le_bytes());
        buf.extend_from_slice(&self.record_size.to_le_bytes());
        buf.extend_from_slice(&self.string_block_size.to_le_bytes());
        buf
    }

    /// Expected total file size based on header values.
    pub fn expected_file_size(&self) -> usize {
        HEADER_SIZE
            + (self.record_count as usize * self.record_size as usize)
            + self.string_block_size as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_header_bytes(
        magic: &[u8; 4],
        record_count: u32,
        field_count: u32,
        record_size: u32,
        string_block_size: u32,
    ) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(magic);
        buf.extend_from_slice(&record_count.to_le_bytes());
        buf.extend_from_slice(&field_count.to_le_bytes());
        buf.extend_from_slice(&record_size.to_le_bytes());
        buf.extend_from_slice(&string_block_size.to_le_bytes());
        buf
    }

    #[test]
    fn parse_valid_header() {
        let data = make_header_bytes(b"WDBC", 10, 5, 20, 100);
        let header = DbcHeader::read(&data).unwrap();
        assert_eq!(header.record_count, 10);
        assert_eq!(header.field_count, 5);
        assert_eq!(header.record_size, 20);
        assert_eq!(header.string_block_size, 100);
    }

    #[test]
    fn reject_bad_magic() {
        let data = make_header_bytes(b"XDBC", 10, 5, 20, 100);
        let err = DbcHeader::read(&data).unwrap_err();
        assert!(matches!(err, DbcError::InvalidMagic));
    }

    #[test]
    fn reject_mismatched_record_size() {
        let data = make_header_bytes(b"WDBC", 10, 5, 24, 100);
        let err = DbcHeader::read(&data).unwrap_err();
        assert!(matches!(err, DbcError::InvalidRecordSize { .. }));
    }

    #[test]
    fn reject_truncated_input() {
        let data = b"WDBC\x00\x00";
        let err = DbcHeader::read(data).unwrap_err();
        assert!(matches!(err, DbcError::UnexpectedEof));
    }

    #[test]
    fn round_trip() {
        let original = DbcHeader {
            record_count: 42,
            field_count: 8,
            record_size: 32,
            string_block_size: 256,
        };
        let bytes = original.write();
        let parsed = DbcHeader::read(&bytes).unwrap();
        assert_eq!(original, parsed);
    }
}

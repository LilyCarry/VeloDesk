use crate::messages::VideoCodec;
use thiserror::Error;

pub const FRAME_MAGIC: [u8; 4] = *b"VDFR";
pub const FRAME_HEADER_LEN: usize = 24;

pub const FLAG_KEYFRAME: u8 = 1 << 0;
pub const FLAG_HDR: u8 = 1 << 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinaryFrameHeader {
    pub codec: VideoCodec,
    pub is_keyframe: bool,
    pub is_hdr: bool,
    pub monitor_id: u16,
    pub width: u32,
    pub height: u32,
    pub timestamp_us: u64,
}

#[derive(Debug, Error)]
pub enum FrameDecodeError {
    #[error("frame buffer too short: {0} bytes")]
    TooShort(usize),
    #[error("invalid frame magic")]
    InvalidMagic,
    #[error("unknown codec byte: {0}")]
    UnknownCodec(u8),
}

impl BinaryFrameHeader {
    pub fn write_to(&self, dst: &mut [u8; FRAME_HEADER_LEN]) {
        dst[0..4].copy_from_slice(&FRAME_MAGIC);
        dst[4] = self.codec.to_wire_byte();
        let mut flags = 0u8;
        if self.is_keyframe {
            flags |= FLAG_KEYFRAME;
        }
        if self.is_hdr {
            flags |= FLAG_HDR;
        }
        dst[5] = flags;
        dst[6..8].copy_from_slice(&self.monitor_id.to_le_bytes());
        dst[8..12].copy_from_slice(&self.width.to_le_bytes());
        dst[12..16].copy_from_slice(&self.height.to_le_bytes());
        dst[16..24].copy_from_slice(&self.timestamp_us.to_le_bytes());
    }

    pub fn encode_frame(&self, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(FRAME_HEADER_LEN + payload.len());
        let mut hdr = [0u8; FRAME_HEADER_LEN];
        self.write_to(&mut hdr);
        out.extend_from_slice(&hdr);
        out.extend_from_slice(payload);
        out
    }

    pub fn decode_frame(buf: &[u8]) -> Result<(Self, &[u8]), FrameDecodeError> {
        if buf.len() < FRAME_HEADER_LEN {
            return Err(FrameDecodeError::TooShort(buf.len()));
        }
        if buf[0..4] != FRAME_MAGIC {
            return Err(FrameDecodeError::InvalidMagic);
        }
        let codec = VideoCodec::from_wire_byte(buf[4])
            .ok_or(FrameDecodeError::UnknownCodec(buf[4]))?;
        let flags = buf[5];
        let monitor_id = u16::from_le_bytes([buf[6], buf[7]]);
        let width = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let height = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let timestamp_us = u64::from_le_bytes([
            buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23],
        ]);
        let header = Self {
            codec,
            is_keyframe: (flags & FLAG_KEYFRAME) != 0,
            is_hdr: (flags & FLAG_HDR) != 0,
            monitor_id,
            width,
            height,
            timestamp_us,
        };
        Ok((header, &buf[FRAME_HEADER_LEN..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_frame_roundtrip() {
        let header = BinaryFrameHeader {
            codec: VideoCodec::HevcHdr10,
            is_keyframe: true,
            is_hdr: true,
            monitor_id: 2,
            width: 2560,
            height: 1440,
            timestamp_us: 123_456_789,
        };
        let payload = [1u8, 2, 3, 4, 5, 6];
        let encoded = header.encode_frame(&payload);
        assert_eq!(encoded.len(), FRAME_HEADER_LEN + payload.len());
        let (decoded, rest) = BinaryFrameHeader::decode_frame(&encoded).unwrap();
        assert_eq!(decoded, header);
        assert_eq!(rest, &payload);
    }

    #[test]
    fn invalid_magic_rejected() {
        let mut data = [0u8; 32];
        data[0..4].copy_from_slice(b"NOPE");
        assert!(matches!(
            BinaryFrameHeader::decode_frame(&data),
            Err(FrameDecodeError::InvalidMagic)
        ));
    }
}

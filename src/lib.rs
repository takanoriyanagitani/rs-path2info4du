use core::time::Duration;

use std::io;

use std::fs::Metadata;
use std::time::SystemTime;

use io::BufWriter;
use io::Write;

use io::BufRead;
use io::Read;

use time::Date;
use time::Month;
use time::OffsetDateTime;

pub struct Info32x4 {
    /// file type enum like wasi p1. e.g., 0:unknown, 1:block, 2: char, ...
    pub file_type: u32,

    /// the size of the entry(can be inexact).
    pub len: f32,

    pub modified_dostime: u32,

    /// the suffix of the path up to 4 bytes, padded with " ".
    pub suffix: [u8; 4],
}

impl Default for Info32x4 {
    fn default() -> Self {
        Self {
            file_type: 0,
            len: 0.0,
            modified_dostime: (((1 << 5) | 1) << 16),
            suffix: [0; 4],
        }
    }
}

impl Info32x4 {
    pub fn to_writer<W>(&self, wtr: &mut W) -> Result<(), io::Error>
    where
        W: Write,
    {
        let ttyp: [u8; 4] = self.file_type.to_le_bytes();
        let ltyp: [u8; 4] = self.len.to_le_bytes();
        let mtyp: [u8; 4] = self.modified_dostime.to_le_bytes();
        let styp: [u8; 4] = self.suffix;

        wtr.write_all(&ttyp)?;
        wtr.write_all(&ltyp)?;
        wtr.write_all(&mtyp)?;
        wtr.write_all(&styp)?;

        Ok(())
    }
}

/// Converts the metadata to the file type enum.
///
/// - 0: unknown
/// - 1: block device
/// - 2: character device
/// - 3: directory
/// - 4: regular file
/// - 5: socket dgram
/// - 6: socket stream
/// - 7: symbolic link
pub fn met2typ(meta: &Metadata) -> u32 {
    let isd: bool = meta.is_dir();
    let isf: bool = meta.is_file();
    let isl: bool = meta.is_symlink();

    match (isd, isf, isl) {
        (_, _, true) => 7,
        (_, true, _) => 4,
        (true, _, _) => 3,
        _ => 0,
    }
}

pub fn dostime(year: i32, month: u8, day: u8, h: u8, m: u8, s: u8) -> Result<u32, io::Error> {
    let y: u32 = year.try_into().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("positive year expected: {year}"),
        )
    })?;

    let y1980: u32 = y.saturating_sub(1980);
    let ychk: bool = y1980 <= 127;
    let y7: u8 = match ychk {
        true => (y1980 & 0x7f) as u8,
        false => i8::MAX as u8,
    };

    let m4: u8 = month & 0x0f;
    let d5: u8 = day & 0x1f;

    let y16: u16 = y7.into();
    let m16: u16 = m4.into();
    let d16: u16 = d5.into();

    let ymd16: u16 = (y16 << 9) | (m16 << 5) | d16;
    let ymd32: u32 = ymd16.into();

    let h5: u8 = h & 0x1f;
    let m6: u8 = m & 0x3f;
    let s5: u8 = (s & 0x3f) >> 1;

    let h16: u16 = h5.into();
    let m16: u16 = m6.into();
    let s16: u16 = s5.into();

    let hms16: u16 = (h16 << 11) | (m16 << 5) | s16;
    let hms32: u32 = hms16.into();

    let dostime32: u32 = (ymd32 << 16) | hms32;

    Ok(dostime32)
}

pub fn unixtime2dostime(unixtime: u64) -> Result<u32, io::Error> {
    let odt = OffsetDateTime::from_unix_timestamp(unixtime as i64).map_err(io::Error::other)?;

    let dt: Date = odt.date();

    let year: i32 = dt.year();
    let month: Month = dt.month();
    let day: u8 = dt.day();

    let (h, m, s) = odt.to_hms();

    dostime(year, month as u8, day, h, m, s)
}

pub fn time2dostime(tim: SystemTime) -> Result<u32, io::Error> {
    let epoch: SystemTime = SystemTime::UNIX_EPOCH;
    let dur: Duration = tim.duration_since(epoch).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("positive unixtime expected. got={tim:#?}: {e}"),
        )
    })?;
    let unixtime: u64 = dur.as_secs();
    unixtime2dostime(unixtime)
}

pub fn meta2info32x4(meta: &Metadata, suffix: [u8; 4]) -> Result<Info32x4, io::Error> {
    let file_type: u32 = met2typ(meta);

    let len64: u64 = meta.len();
    let len: f32 = len64 as f32;

    let modified: SystemTime = meta.modified()?;
    let modified_dostime: u32 = time2dostime(modified)?;

    Ok(Info32x4 {
        file_type,
        len,
        modified_dostime,
        suffix,
    })
}

pub fn filename2suffix32(filename: &[u8], pad: u8) -> [u8; 4] {
    let mut iname = filename.iter();

    let o0: Option<&u8> = iname.next_back();
    let o1: Option<&u8> = iname.next_back();
    let o2: Option<&u8> = iname.next_back();
    let o3: Option<&u8> = iname.next_back();

    let p0: u8 = o0.copied().unwrap_or(pad);
    let p1: u8 = o1.copied().unwrap_or(pad);
    let p2: u8 = o2.copied().unwrap_or(pad);
    let p3: u8 = o3.copied().unwrap_or(pad);

    [p3, p2, p1, p0]
}

pub fn path2info(pat: &[u8], pad: u8) -> Result<Info32x4, io::Error> {
    let spat: &str = std::str::from_utf8(pat).unwrap_or_default();
    let met: Metadata = std::fs::symlink_metadata(spat)?;
    let suffix: [u8; 4] = filename2suffix32(pat, pad);
    meta2info32x4(&met, suffix)
}

pub fn rdr2info2wtr<R, W>(
    mut rdr: R,
    mut wtr: W,
    pad: u8,
    max_line_len: u16,
) -> Result<(), io::Error>
where
    R: BufRead,
    W: Write,
{
    let mut buf: Vec<u8> = vec![];
    let mr: &mut R = &mut rdr;
    loop {
        buf.clear();

        let mut taken = mr.take(max_line_len.into());
        let cnt: usize = taken.read_until(b'\n', &mut buf)?;
        if 0 == cnt {
            return wtr.flush();
        }

        let nolf: &[u8] = buf.trim_suffix(b"\n");
        let i: Info32x4 = path2info(nolf, pad).unwrap_or_default();
        i.to_writer(&mut wtr)?;
    }
}

pub fn stdin2info2stdout(pad: u8, max_line_len: u16) -> Result<(), io::Error> {
    let o = io::stdout();
    let mut ol = o.lock();
    rdr2info2wtr(
        io::stdin().lock(),
        BufWriter::new(&mut ol),
        pad,
        max_line_len,
    )?;
    ol.flush()
}

pub const PAD_DEFAULT: u8 = b' ';
pub const MAX_LINE_LEN_DEFAULT: u16 = u16::MAX;

pub fn stdin2info2stdout_default() -> Result<(), io::Error> {
    stdin2info2stdout(PAD_DEFAULT, MAX_LINE_LEN_DEFAULT)
}

#[cfg(test)]
mod tests {
    mod unixtime2dostime {

        #[test]
        fn epoch() {
            let d: u32 = crate::unixtime2dostime(0).unwrap();

            let dosdate32: u32 = d >> 16;
            let dostime32: u32 = d & 0xffff;

            let y32: u32 = dosdate32 >> 9;
            let m32: u32 = (dosdate32 >> 5) & 0x0f;
            let d32: u32 = dosdate32 & 0x1f;

            assert_eq!((y32 + 1980, m32, d32), (1980, 1, 1));

            let h32: u32 = dostime32 >> 11;
            let m32: u32 = (dostime32 >> 5) & 0x3f;
            let s32: u32 = dostime32 & 0x1f;

            assert_eq!((h32, m32, s32 << 1), (0, 0, 0));
        }

        #[test]
        fn depoch() {
            let d: u32 = crate::unixtime2dostime(315532800).unwrap();

            let dosdate32: u32 = d >> 16;
            let dostime32: u32 = d & 0xffff;

            let y32: u32 = dosdate32 >> 9;
            let m32: u32 = (dosdate32 >> 5) & 0x0f;
            let d32: u32 = dosdate32 & 0x1f;

            assert_eq!((y32 + 1980, m32, d32), (1980, 1, 1));

            let h32: u32 = dostime32 >> 11;
            let m32: u32 = (dostime32 >> 5) & 0x3f;
            let s32: u32 = dostime32 & 0x1f;

            assert_eq!((h32, m32, s32 << 1), (0, 0, 0));
        }

        #[test]
        fn pgepoch() {
            let d: u32 = crate::unixtime2dostime(946684800).unwrap();

            let dosdate32: u32 = d >> 16;
            let dostime32: u32 = d & 0xffff;

            let y32: u32 = dosdate32 >> 9;
            let m32: u32 = (dosdate32 >> 5) & 0x0f;
            let d32: u32 = dosdate32 & 0x1f;

            assert_eq!((y32 + 1980, m32, d32), (2000, 1, 1));

            let h32: u32 = dostime32 >> 11;
            let m32: u32 = (dostime32 >> 5) & 0x3f;
            let s32: u32 = dostime32 & 0x1f;

            assert_eq!((h32, m32, s32 << 1), (0, 0, 0));
        }

        #[test]
        fn gotime() {
            // 01/02 03:04:05PM '06 -0700
            let d: u32 = crate::unixtime2dostime(1136239445).unwrap();

            let dosdate32: u32 = d >> 16;
            let dostime32: u32 = d & 0xffff;

            let y32: u32 = dosdate32 >> 9;
            let m32: u32 = (dosdate32 >> 5) & 0x0f;
            let d32: u32 = dosdate32 & 0x1f;

            assert_eq!((y32 + 1980, m32, d32), (6 + 2000, 1, 2));

            let h32: u32 = dostime32 >> 11;
            let m32: u32 = (dostime32 >> 5) & 0x3f;
            let s32: u32 = dostime32 & 0x1f;

            assert_eq!((h32, m32, s32 << 1), (3 + (12 + 7), 4, (5 / 2) << 1));
        }
    }
}

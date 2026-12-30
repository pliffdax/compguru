//! One pass over a value either fills it from the bytes of a file or appends
//! it to them, so both directions share one description of the format.
use crate::{Result, fail};

/// Characters of Windows-1251 above ASCII, without the letters А to я.
const UPPER: &str =
    "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—\u{98}™љ›њќћџ\u{a0}ЎўЈ¤Ґ¦§Ё©Є«¬\u{ad}®Ї°±Ііґµ¶·ё№є»јЅѕї";
const MASK: u8 = 0xe7;

pub fn encode(ch: char) -> Option<u8> {
    match ch {
        '\0'..='\x7f' => Some(ch as u8),
        'А'..='я' => Some((ch as u32 - 'А' as u32) as u8 + 0xc0),
        _ => UPPER.chars().position(|c| c == ch).map(|i| i as u8 + 0x80),
    }
}

/// So much of a text as AFDK can hold, with a sign for what its letters do not
/// have.
pub fn fitting(text: &str) -> String {
    let one = |c: char| if encode(c).is_some() { c } else { '?' };
    text.chars().take(255).map(one).collect()
}

fn decode(byte: u8) -> char {
    match byte {
        0..0x80 => byte as char,
        0xc0.. => char::from_u32('А' as u32 + u32::from(byte - 0xc0)).expect("a letter"),
        _ => UPPER.chars().nth(usize::from(byte - 0x80)).expect("64"),
    }
}

/// The last four bytes of a file, before they are mixed with its key.
pub fn hash(bytes: &[u8]) -> u32 {
    let (words, _) = bytes.as_chunks();
    let x = words.iter().fold(0, |x, &w| x ^ u32::from_le_bytes(w));
    let x = x ^ (bytes.len() as u32).rotate_right(19);
    let [b0, b1, b2, b3] = x.to_le_bytes();
    u32::from_le_bytes([b3, b2, b0, b1]) ^ 0x3f5e_770b
}

pub trait Stream {
    fn raw(&mut self, bytes: &mut [u8]) -> Result<()>;

    /// Bytes still to be read, or `None` when the file is being written.
    fn left(&self) -> Option<usize>;

    fn u8(&mut self, v: &mut u8) -> Result<()> {
        self.raw(std::slice::from_mut(v))
    }
    fn u16(&mut self, v: &mut u16) -> Result<()> {
        let mut b = v.to_le_bytes();
        self.raw(&mut b)?;
        *v = u16::from_le_bytes(b);
        Ok(())
    }
    fn i32(&mut self, v: &mut i32) -> Result<()> {
        let mut b = v.to_le_bytes();
        self.raw(&mut b)?;
        *v = i32::from_le_bytes(b);
        Ok(())
    }
    fn f32(&mut self, v: &mut f32) -> Result<()> {
        let mut b = v.to_le_bytes();
        self.raw(&mut b)?;
        *v = f32::from_le_bytes(b);
        Ok(())
    }
    fn f64(&mut self, v: &mut f64) -> Result<()> {
        let mut b = v.to_le_bytes();
        self.raw(&mut b)?;
        *v = f64::from_le_bytes(b);
        Ok(())
    }
    fn text(&mut self, v: &mut String) -> Result<()> {
        let mut bytes = vec![];
        for ch in v.chars() {
            match encode(ch) {
                Some(b) if bytes.len() < 255 => bytes.push(b ^ MASK),
                _ => return fail("afdk_text", v.as_str()),
            }
        }
        let mut len = bytes.len() as u8;
        self.u8(&mut len)?;
        self.bytes(&mut bytes, usize::from(len))?;
        *v = bytes.into_iter().map(|b| decode(b ^ MASK)).collect();
        Ok(())
    }
    /// Bytes whose number is known from other fields.
    fn bytes(&mut self, v: &mut Vec<u8>, len: usize) -> Result<()> {
        match self.left() {
            Some(left) if left < len => return fail("afdk_damaged", ""),
            Some(_) => v.resize(len, 0),
            None if v.len() != len => return fail("afdk_size", ""),
            None => {}
        }
        self.raw(v)
    }
    fn count(&mut self, len: usize) -> Result<usize> {
        let mut n = i32::try_from(len).unwrap_or(-1);
        self.i32(&mut n)?;
        match usize::try_from(n) {
            // Every item takes a byte at least.
            Ok(n) if self.left().is_none_or(|left| n <= left) => Ok(n),
            _ => fail("afdk_damaged", ""),
        }
    }
    fn many<T: Default>(
        &mut self,
        v: &mut Vec<T>,
        each: impl Fn(&mut Self, &mut T) -> Result<()>,
    ) -> Result<()>
    where
        Self: Sized,
    {
        let n = self.count(v.len())?;
        self.known(v, n, each)
    }
    /// Items whose number is known from other fields.
    fn known<T: Default>(
        &mut self,
        v: &mut Vec<T>,
        n: usize,
        each: impl Fn(&mut Self, &mut T) -> Result<()>,
    ) -> Result<()>
    where
        Self: Sized,
    {
        if self.left().is_some() {
            v.clear();
            for _ in 0..n {
                let mut item = T::default();
                each(self, &mut item)?;
                v.push(item);
            }
            return Ok(());
        }
        if v.len() != n {
            return fail("afdk_size", "");
        }
        v.iter_mut().try_for_each(|item| each(self, item))
    }
}

pub struct Reader<'a>(pub &'a [u8]);

impl Stream for Reader<'_> {
    fn raw(&mut self, bytes: &mut [u8]) -> Result<()> {
        let Some((head, tail)) = self.0.split_at_checked(bytes.len()) else {
            return fail("afdk_damaged", "");
        };
        bytes.copy_from_slice(head);
        self.0 = tail;
        Ok(())
    }
    fn left(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Stream for Writer {
    fn raw(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }
    fn left(&self) -> Option<usize> {
        None
    }
}

#[test]
fn every_byte_of_windows_1251_comes_back() {
    for b in 0..=255 {
        assert_eq!(encode(decode(b)), Some(b), "{b}");
    }
}

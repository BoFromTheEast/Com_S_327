use std::io::{self, Write};

pub struct Image {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Image {
    pub fn read(input: &[u8]) -> io::Result<Self> {
        let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
        let mut cursor = 0;
        if token(input, &mut cursor)? != b"P5" {
            return Err(invalid("expected a binary P5 PGM image"));
        }
        let mut number = || -> io::Result<usize> {
            let value = token(input, &mut cursor)?;
            std::str::from_utf8(value)
                .ok()
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| invalid("invalid number in PGM header"))
        };
        let width = number()?;
        let height = number()?;
        let max = number()?;
        if width == 0 || height == 0 || !(1..=65535).contains(&max) {
            return Err(invalid("invalid PGM dimensions or maximum gray value"));
        }
        // Consume the raster separator without dropping whitespace-valued pixels.
        if !input.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            return Err(invalid("missing PGM raster separator"));
        }
        cursor += if input.get(cursor..cursor + 2) == Some(b"\r\n") {
            2
        } else {
            1
        };
        let count = width
            .checked_mul(height)
            .ok_or_else(|| invalid("PGM dimensions overflow"))?;
        let bytes_per_sample = if max < 256 { 1 } else { 2 };
        let byte_count = count
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| invalid("PGM raster size overflow"))?;
        let raster = input[cursor..]
            .get(..byte_count)
            .ok_or_else(|| invalid("truncated PGM raster"))?;
        let mut pixels = Vec::with_capacity(count);
        for sample in raster.chunks_exact(bytes_per_sample) {
            let value = match *sample {
                [value] => usize::from(value),
                [high, low] => usize::from(u16::from_be_bytes([high, low])),
                _ => unreachable!(),
            };
            if value > max {
                return Err(invalid("PGM sample exceeds the maximum gray value"));
            }
            pixels.push(((value * 255 + max / 2) / max) as u8);
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn sobel(&self) -> Self {
        const X: [[i32; 3]; 3] = [[-1, 0, 1], [-2, 0, 2], [-1, 0, 1]];
        const Y: [[i32; 3]; 3] = [[-1, -2, -1], [0, 0, 0], [1, 2, 1]];
        let mut pixels = vec![0; self.pixels.len()];
        for y in 1..self.height - 1 {
            for x in 1..self.width - 1 {
                let (mut gx, mut gy) = (0, 0);
                for row in 0..3 {
                    for col in 0..3 {
                        let pixel =
                            i32::from(self.pixels[(y + row - 1) * self.width + x + col - 1]);
                        gx += pixel * X[row][col];
                        gy += pixel * Y[row][col];
                    }
                }
                pixels[y * self.width + x] = f64::from(gx * gx + gy * gy).sqrt().min(255.0) as u8;
            }
        }
        Self {
            width: self.width,
            height: self.height,
            pixels,
        }
    }

    pub fn write(&self, mut output: impl Write) -> io::Result<()> {
        write!(output, "P5\n{} {}\n255\n", self.width, self.height)?;
        output.write_all(&self.pixels)
    }
}

fn token<'a>(input: &'a [u8], cursor: &mut usize) -> io::Result<&'a [u8]> {
    loop {
        while input.get(*cursor).is_some_and(u8::is_ascii_whitespace) {
            *cursor += 1;
        }
        if input.get(*cursor) != Some(&b'#') {
            break;
        }
        while input
            .get(*cursor)
            .is_some_and(|byte| !matches!(byte, b'\n' | b'\r'))
        {
            *cursor += 1;
        }
    }
    let start = *cursor;
    while input
        .get(*cursor)
        .is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b'#')
    {
        *cursor += 1;
    }
    if start == *cursor {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incomplete PGM header",
        ));
    }
    Ok(&input[start..*cursor])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sobel_handles_unsigned_samples_and_keeps_the_border_black() {
        let image =
            Image::read(b"P5\n# fixture\n3 3\n255\n\x20\x20\xff\x20\x20\xff\x20\x20\xff").unwrap();
        assert_eq!(image.pixels[0], 32);
        assert_eq!(image.sobel().pixels, [0, 0, 0, 0, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn parses_sixteen_bit_samples_and_rejects_truncation() {
        let image = Image::read(b"P5\r\n2 1\r\n1023\r\n\x02\x00\x03\xff").unwrap();
        assert_eq!(image.pixels, [128, 255]);
        assert!(Image::read(b"P5\n2 1\n1023\n\x00").is_err());
    }
}

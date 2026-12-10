use std::io::{self, IsTerminal, Read, Write};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Escape,
    Idle,
    Eof,
}

pub struct Terminal {
    settings: Option<String>,
    timed: bool,
}

impl Terminal {
    pub fn new(timed: bool) -> io::Result<Self> {
        let mut terminal = Self {
            settings: None,
            timed,
        };
        if io::stdin().is_terminal() && io::stdout().is_terminal() {
            let settings = Command::new("stty")
                .arg("-g")
                .stdin(Stdio::inherit())
                .output()?;
            if !settings.status.success() {
                return Err(io::Error::other("could not read terminal settings"));
            }
            terminal.settings = Some(String::from_utf8_lossy(&settings.stdout).trim().into());
            stty(&["-icanon", "-echo", "-isig", "min", "0", "time", "1"])?;
        }
        Ok(terminal)
    }

    pub fn interactive(&self) -> bool {
        self.settings.is_some()
    }

    pub fn show(&self, contents: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        let contents = if self.interactive() {
            write!(out, "\x1b[?25l\x1b[2J\x1b[H")?;
            contents.strip_suffix('\n').unwrap_or(contents)
        } else {
            contents
        };
        out.write_all(contents.as_bytes())?;
        out.flush()
    }

    pub fn key(&self) -> io::Result<Key> {
        let byte = loop {
            match read_byte()? {
                Some(byte) => break byte,
                None if !self.interactive() => return Ok(Key::Eof),
                None if self.timed => return Ok(Key::Idle),
                None => continue,
            }
        };
        Ok(match byte {
            3 | 4 => Key::Eof,
            27 if self.interactive() => {
                if !matches!(read_byte()?, Some(b'[' | b'O')) {
                    return Ok(Key::Escape);
                }
                match read_byte()? {
                    Some(b'A') => Key::Up,
                    Some(b'B') => Key::Down,
                    Some(b'C') => Key::Right,
                    Some(b'D') => Key::Left,
                    Some(b'H') => Key::Home,
                    Some(b'F') => Key::End,
                    Some(number @ (b'1' | b'4' | b'5' | b'6')) if read_byte()? == Some(b'~') => {
                        match number {
                            b'1' => Key::Home,
                            b'4' => Key::End,
                            b'5' => Key::PageUp,
                            _ => Key::PageDown,
                        }
                    }
                    _ => Key::Escape,
                }
            }
            27 => Key::Escape,
            byte if byte.is_ascii() => Key::Char(char::from(byte)),
            _ => Key::Idle,
        })
    }

    pub fn line(&self, prompt: &str) -> io::Result<Option<String>> {
        if self.interactive() {
            print!("\r\x1b[K\x1b[?25h");
        }
        print!("{prompt}");
        io::stdout().flush()?;
        let mut line = String::new();
        loop {
            match self.key()? {
                Key::Eof | Key::Escape => return Ok(None),
                Key::Char('\n' | '\r') => return Ok(Some(line)),
                Key::Char('\x08' | '\x7f') if line.pop().is_some() && self.interactive() => {
                    print!("\x08 \x08");
                    io::stdout().flush()?;
                }
                Key::Char(c) if !c.is_control() => {
                    line.push(c);
                    if self.interactive() {
                        print!("{c}");
                        io::stdout().flush()?;
                    }
                }
                _ => {}
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Some(settings) = &self.settings {
            let _ = stty(&[settings]);
            let _ = io::stdout().write_all(b"\x1b[0m\x1b[?25h\n");
        }
    }
}

fn read_byte() -> io::Result<Option<u8>> {
    let mut byte = [0];
    Ok((io::stdin().read(&mut byte)? == 1).then_some(byte[0]))
}

fn stty(args: &[&str]) -> io::Result<()> {
    if Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .status()?
        .success()
    {
        Ok(())
    } else {
        Err(io::Error::other("could not set terminal mode"))
    }
}

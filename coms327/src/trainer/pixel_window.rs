#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) enum Key {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Quit,
    Closed,
    Digit(u8),
    Shortcut(char),
}

#[cfg(not(target_os = "macos"))]
pub(super) struct Window;

#[cfg(not(target_os = "macos"))]
impl Window {
    pub(super) fn open(_width: usize, _height: usize) -> Result<Self, String> {
        Err("The pixel battle window currently uses macOS AppKit.".into())
    }

    pub(super) fn present(&mut self, _pixels: &[u32]) -> Result<Vec<Key>, String> {
        unreachable!("unsupported platform cannot open the battle window")
    }
}

#[cfg(target_os = "macos")]
pub(super) use native::Window;

#[cfg(target_os = "macos")]
mod native {
    use super::Key;
    use std::fs::{self, DirBuilder, OpenOptions};
    use std::io::{self, BufRead, BufReader, Write};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    use std::path::PathBuf;
    use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::thread;
    use std::time::Duration;

    const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/coms327-battle-helper"));
    static UNIQUE_ID: AtomicU64 = AtomicU64::new(0);

    pub(crate) struct Window {
        process: Child,
        input: ChildStdin,
        replies: Receiver<io::Result<String>>,
        buffer: Vec<u8>,
        count: usize,
        _helper: Helper,
    }

    impl Window {
        pub(crate) fn open(width: usize, height: usize) -> Result<Self, String> {
            if HELPER.is_empty() {
                return Err("The macOS battle window could not be built.".into());
            }
            Self::spawn(width, height).map_err(|error| error.to_string())
        }

        fn spawn(width: usize, height: usize) -> io::Result<Self> {
            let helper = Helper::create()?;
            let mut process = Command::new(helper.executable())
                .args([width.to_string(), height.to_string()])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let input = process.stdin.take().expect("helper stdin is piped");
            let output = process.stdout.take().expect("helper stdout is piped");
            let (send, replies) = mpsc::sync_channel(1);
            let count = width * height;
            let window = Self {
                process,
                input,
                replies,
                count,
                buffer: Vec::with_capacity(count * 4),
                _helper: helper,
            };
            thread::Builder::new()
                .name("battle-window-input".into())
                .spawn(move || {
                    for line in BufReader::<ChildStdout>::new(output).lines() {
                        if send.send(line).is_err() {
                            break;
                        }
                    }
                })?;
            let ready = window.reply()?;
            if ready.trim() != "ready" {
                return Err(io::Error::other("The native battle window failed to start"));
            }
            Ok(window)
        }

        pub(crate) fn present(&mut self, pixels: &[u32]) -> Result<Vec<Key>, String> {
            if pixels.len() != self.count {
                return Err("Battle frame has incorrect dimensions.".into());
            }
            self.buffer.clear();
            self.buffer
                .extend(pixels.iter().flat_map(|color| color.to_le_bytes()));
            self.input
                .write_all(&self.buffer)
                .map_err(|error| error.to_string())?;
            let input = self.reply().map_err(|error| error.to_string())?;
            Ok(input.split_whitespace().filter_map(key).collect())
        }

        fn reply(&self) -> io::Result<String> {
            self.replies
                .recv_timeout(Duration::from_secs(4))
                .map_err(|error| match error {
                    mpsc::RecvTimeoutError::Timeout => io::Error::new(
                        io::ErrorKind::TimedOut,
                        "The native battle window stopped responding",
                    ),
                    mpsc::RecvTimeoutError::Disconnected => io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "The native battle window closed",
                    ),
                })?
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    fn key(raw: &str) -> Option<Key> {
        Some(match raw {
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "confirm" => Key::Confirm,
            "back" => Key::Back,
            "quit" => Key::Quit,
            "closed" => Key::Closed,
            _ => match *raw.as_bytes() {
                [digit @ b'1'..=b'9'] => Key::Digit(digit - b'0'),
                [shortcut @ (b'p' | b'r' | b's' | b'b' | b'f')] => {
                    Key::Shortcut(char::from(shortcut))
                }
                _ => return None,
            },
        })
    }

    struct Helper(PathBuf);

    impl Helper {
        fn create() -> io::Result<Self> {
            let root = std::env::temp_dir();
            let directory = loop {
                let number = UNIQUE_ID.fetch_add(1, Ordering::Relaxed);
                let directory =
                    root.join(format!("coms327-battle-{}-{number}", std::process::id()));
                match DirBuilder::new().mode(0o700).create(&directory) {
                    Ok(()) => break directory,
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            };

            let helper = Self(directory);
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o700)
                .open(helper.executable())?;
            file.write_all(HELPER)?;
            Ok(helper)
        }

        fn executable(&self) -> PathBuf {
            self.0.join("coms327-battle")
        }
    }

    impl Drop for Helper {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.executable());
            let _ = fs::remove_dir(&self.0);
        }
    }
}

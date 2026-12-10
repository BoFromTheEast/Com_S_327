use std::env;
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

pub fn data_directory() -> Option<PathBuf> {
    if let Some(path) = env::var_os("POKE327_DATA") {
        return Some(PathBuf::from(path));
    }
    let home = env::var_os("HOME").map(PathBuf::from);
    [
        home.map(|path| path.join(".poke327/pokedex/pokedex/data/csv")),
        Some(PathBuf::from("/share/cs327/pokedex/pokedex/data/csv")),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_dir())
}

pub struct Table {
    path: PathBuf,
    lines: BufReader<File>,
    header: Vec<String>,
    line: usize,
    buffer: String,
}

impl Table {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let file = File::open(path).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", path.display()))
        })?;
        let mut table = Self {
            path: path.into(),
            lines: BufReader::new(file),
            header: Vec::new(),
            line: 0,
            buffer: String::new(),
        };
        table.header = table
            .record()?
            .ok_or_else(|| table.invalid("missing header"))?;
        if let Some(first) = table.header.first_mut() {
            *first = first.trim_start_matches('\u{feff}').to_owned();
        }
        Ok(table)
    }

    pub fn columns<const N: usize>(&self, names: [&str; N]) -> io::Result<[usize; N]> {
        let mut indices = [0; N];
        for (index, name) in indices.iter_mut().zip(names) {
            *index = self
                .header
                .iter()
                .position(|field| field == name)
                .ok_or_else(|| self.invalid(format_args!("missing column {name}")))?;
        }
        Ok(indices)
    }

    pub fn header(&self) -> &[String] {
        &self.header
    }

    pub fn row(&mut self) -> io::Result<Option<Vec<String>>> {
        let row = self.record()?;
        if let Some(fields) = &row {
            if fields.len() != self.header.len() {
                return Err(self.invalid(format_args!(
                    "expected {} columns, found {}",
                    self.header.len(),
                    fields.len()
                )));
            }
        }
        Ok(row)
    }

    pub fn number<T: std::str::FromStr>(&self, row: &[String], column: usize) -> io::Result<T> {
        row[column].parse().map_err(|_| {
            self.invalid(format_args!(
                "invalid value {:?} in {}",
                row[column], self.header[column]
            ))
        })
    }

    fn record(&mut self) -> io::Result<Option<Vec<String>>> {
        self.buffer.clear();
        loop {
            if self.lines.read_line(&mut self.buffer)? == 0 {
                if self.buffer.is_empty() {
                    return Ok(None);
                }
                return Err(self.invalid("unterminated quoted field"));
            }
            self.line += 1;
            let line = self.buffer.strip_suffix('\n').unwrap_or(&self.buffer);
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.is_empty() {
                self.buffer.clear();
                continue;
            }
            match parse_record(line) {
                Ok(Some(fields)) => return Ok(Some(fields)),
                Ok(None) => continue,
                Err(message) => return Err(self.invalid(message)),
            }
        }
    }

    fn invalid(&self, message: impl fmt::Display) -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}:{}: {message}", self.path.display(), self.line),
        )
    }
}

fn parse_record(input: &str) -> Result<Option<Vec<String>>, &'static str> {
    let mut fields = Vec::new();
    let mut chars = input.chars().peekable();
    loop {
        let mut field = String::new();
        if chars.next_if_eq(&'"').is_some() {
            loop {
                match chars.next() {
                    Some('"') if chars.next_if_eq(&'"').is_some() => field.push('"'),
                    Some('"') => break,
                    Some(ch) => field.push(ch),
                    None => return Ok(None),
                }
            }
            if chars.peek().is_some_and(|ch| *ch != ',') {
                return Err("unexpected character after quoted field");
            }
        } else {
            while let Some(ch) = chars.next_if(|ch| *ch != ',') {
                if ch == '"' {
                    return Err("unexpected quote in unquoted field");
                }
                field.push(ch);
            }
        }
        fields.push(field);
        if chars.next().is_none() {
            return Ok(Some(fields));
        }
    }
}

pub fn write_row(mut output: impl io::Write, fields: &[String]) -> io::Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if index != 0 {
            output.write_all(b",")?;
        }
        if field.contains([',', '"', '\r', '\n']) {
            write!(output, "\"{}\"", field.replace('"', "\"\""))?;
        } else {
            output.write_all(field.as_bytes())?;
        }
    }
    output.write_all(b"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_handles_empty_fields_embedded_commas_quotes_and_line_breaks() {
        let input = "1,\"a,\"\"b\"\"\nc\",";
        let fields = parse_record(input).unwrap().unwrap();
        assert_eq!(fields, ["1", "a,\"b\"\nc", ""]);
        let mut output = Vec::new();
        write_row(&mut output, &fields).unwrap();
        assert_eq!(output, format!("{input}\n").as_bytes());
        assert!(parse_record("1,\"incomplete").unwrap().is_none());
    }
}

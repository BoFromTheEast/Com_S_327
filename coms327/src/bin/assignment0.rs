use coms327::{main_result, pgm::Image};
use std::fs::{self, File};

const USAGE: &str = "Usage: assignment0 <input.pgm> [output.pgm]";

fn main() {
    main_result(|| {
        let mut args = std::env::args_os().skip(1);
        let input = args.next().ok_or(USAGE)?;
        if input == "--help" || input == "-h" {
            println!("{USAGE}");
            return Ok(());
        }
        let output = args.next().unwrap_or_else(|| "sobel.pgm".into());
        if args.next().is_some() {
            return Err(USAGE.into());
        }
        let image = Image::read(&fs::read(input)?)?;
        image.sobel().write(File::create(output)?)?;
        Ok(())
    });
}

use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use crabular::{TableBuilder, TableStyle};
use serde_json::Value;

/// Convert CSV, TSV, SSV, JSON or JSONL input into a rendered ASCII table.
///
/// The field separator (-S) must be a single-byte ASCII character;
/// multi-byte separators are rejected with an error.
#[derive(Debug, Parser)]
#[command(name = "crabular", author, version)]
struct Cli {
    #[arg(short, long, value_enum, default_value = "modern")]
    style: StyleArg,

    #[arg(short, long)]
    input: Option<PathBuf>,

    #[arg(short, long)]
    output: Option<PathBuf>,

    #[arg(short = 'S', long, default_value = ",")]
    separator: String,

    #[arg(long, value_enum, default_value = "csv")]
    format: DataFormat,

    #[arg(long, default_value = "false")]
    no_header: bool,

    #[arg(long, default_value = "false")]
    skip_header: bool,

    #[arg(long, value_name = "N")]
    truncate: Option<usize>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum DataFormat {
    Csv,
    Tsv,
    Ssv,
    Json,
    Jsonl,
}

impl DataFormat {
    fn default_separator(self) -> &'static str {
        match self {
            DataFormat::Csv | DataFormat::Json | DataFormat::Jsonl => ",",
            DataFormat::Tsv => "\t",
            DataFormat::Ssv => " ",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum StyleArg {
    Classic,
    Modern,
    Minimal,
    Compact,
    Markdown,
}

impl From<StyleArg> for TableStyle {
    fn from(val: StyleArg) -> Self {
        match val {
            StyleArg::Classic => TableStyle::Classic,
            StyleArg::Modern => TableStyle::Modern,
            StyleArg::Minimal => TableStyle::Minimal,
            StyleArg::Compact => TableStyle::Compact,
            StyleArg::Markdown => TableStyle::Markdown,
        }
    }
}

#[derive(Debug)]
struct RowData {
    headers: Option<Vec<String>>,
    rows: Vec<Vec<String>>,
}

enum DataParser {
    Csv(CsvParser),
    Json(JsonParser),
    Jsonl(JsonlParser),
}

impl DataParser {
    fn parse(&mut self, reader: Box<dyn Read>) -> io::Result<RowData> {
        match self {
            DataParser::Csv(p) => p.parse(reader),
            DataParser::Json(_) => JsonParser::parse(reader),
            DataParser::Jsonl(_) => JsonlParser::parse(reader),
        }
    }
}

struct CsvParser {
    separator: String,
    no_header: bool,
    skip_header: bool,
}

impl CsvParser {
    fn parse(&mut self, mut reader: Box<dyn Read>) -> io::Result<RowData> {
        let mut separator_chars = self.separator.chars();
        let (Some(separator_char), None) = (separator_chars.next(), separator_chars.next()) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "separator must be a single-byte ASCII character",
            ));
        };
        let separator_byte = u8::try_from(separator_char)
            .ok()
            .filter(u8::is_ascii)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "separator must be a single-byte ASCII character",
                )
            })?;

        let mut rdr: csv::Reader<_> = csv::ReaderBuilder::new()
            .has_headers(false)
            .delimiter(separator_byte)
            .from_reader(&mut *reader);

        let mut headers: Option<Vec<String>> = None;
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut first_row = true;

        for result in rdr.records() {
            let record: csv::StringRecord = result?;
            let row: Vec<String> = record.iter().map(ToString::to_string).collect();

            if self.skip_header && first_row {
                first_row = false;
                continue;
            }

            first_row = false;

            if self.no_header || self.skip_header {
                rows.push(row);
            } else if headers.is_none() {
                headers = Some(row);
            } else {
                rows.push(row);
            }
        }

        Ok(RowData { headers, rows })
    }
}

fn extract_row(obj: &serde_json::Map<String, Value>, keys: &mut Vec<String>) -> Vec<String> {
    if keys.is_empty() {
        *keys = obj.keys().cloned().collect();
    }

    keys.iter()
        .map(|k| {
            let v = obj.get(k);
            match v {
                Some(Value::String(s)) => s.clone(),
                Some(v) => serde_json::to_string(v).unwrap_or_default(),
                None => String::new(),
            }
        })
        .collect()
}

struct JsonParser;

impl JsonParser {
    fn new() -> Self {
        Self
    }

    fn parse(mut reader: Box<dyn Read>) -> io::Result<RowData> {
        let mut content = String::new();
        reader.read_to_string(&mut content)?;

        let value: Value = match serde_json::from_str(&content) {
            Ok(v) => v,
            Err(_) => {
                return Ok(RowData {
                    headers: None,
                    rows: vec![vec!["Invalid JSON format".to_string()]],
                });
            }
        };

        let mut keys: Vec<String> = Vec::new();
        let rows: Vec<Vec<String>> = match value {
            Value::Array(arr) => arr
                .iter()
                .filter_map(|item| {
                    if let Value::Object(obj) = item {
                        Some(extract_row(obj, &mut keys))
                    } else {
                        None
                    }
                })
                .collect(),
            Value::Object(obj) => {
                vec![extract_row(&obj, &mut keys)]
            }
            _ => vec![],
        };

        let headers = if keys.is_empty() { None } else { Some(keys) };

        Ok(RowData { headers, rows })
    }
}

struct JsonlParser;

impl JsonlParser {
    fn new() -> Self {
        Self
    }

    fn parse(mut reader: Box<dyn Read>) -> io::Result<RowData> {
        let mut content = String::new();
        reader.read_to_string(&mut content)?;

        let mut keys: Vec<String> = Vec::new();
        let rows: Vec<Vec<String>> = content
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| {
                let value: Value = serde_json::from_str(line).ok()?;
                if let Value::Object(obj) = &value {
                    Some(extract_row(obj, &mut keys))
                } else {
                    None
                }
            })
            .collect();

        let headers = if keys.is_empty() { None } else { Some(keys) };

        Ok(RowData { headers, rows })
    }
}

fn create_parser(args: &Cli, separator: String) -> DataParser {
    match args.format {
        DataFormat::Csv | DataFormat::Tsv | DataFormat::Ssv => DataParser::Csv(CsvParser {
            separator,
            no_header: args.no_header,
            skip_header: args.skip_header,
        }),
        DataFormat::Json => DataParser::Json(JsonParser::new()),
        DataFormat::Jsonl => DataParser::Jsonl(JsonlParser::new()),
    }
}

fn main() -> io::Result<()> {
    let args = Cli::parse();

    let style: TableStyle = args.style.into();

    let mut builder = TableBuilder::new().style(style);
    if let Some(limit) = args.truncate {
        builder = builder.truncate(limit);
    }

    let file: Box<dyn Read> = if let Some(input_path) = &args.input {
        if input_path.as_os_str() == "-" {
            Box::new(io::stdin())
        } else {
            Box::new(fs::File::open(input_path)?)
        }
    } else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "No input specified. Use -i FILE or pipe data via stdin",
        ));
    };

    let separator = if args.separator == "," {
        args.format.default_separator().to_string()
    } else {
        args.separator.clone()
    };

    let mut data_parser = create_parser(&args, separator);
    let data = data_parser.parse(file)?;

    if let Some(headers) = data.headers {
        builder = builder.header(headers.iter().map(String::as_str).collect::<Vec<_>>());
    }

    for row in &data.rows {
        builder = builder.row(row.iter().map(String::as_str).collect::<Vec<_>>());
    }

    let output = builder.render();

    if let Some(output_path) = args.output {
        fs::write(output_path, &output)?;
    } else {
        print!("{output}");
    }

    Ok(())
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "tests assert; working code returns errors"
)]
mod tests {
    use std::io::Cursor;

    use super::*;

    // Goal: a multi-byte separator is rejected with InvalidInput instead of
    // being silently byte-truncated.
    #[test]
    fn multi_byte_separator_is_rejected() {
        let mut parser = CsvParser {
            separator: "\u{00a7}".to_string(),
            no_header: false,
            skip_header: false,
        };
        let err = parser
            .parse(Box::new(Cursor::new(b"a;b\n1;2\n".to_vec())))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }

    // Goal: a single-byte separator still parses headers and rows.
    #[test]
    fn single_byte_separator_parses() {
        let mut parser = CsvParser {
            separator: ";".to_string(),
            no_header: false,
            skip_header: false,
        };
        let data = parser
            .parse(Box::new(Cursor::new(b"a;b\n1;2\n".to_vec())))
            .unwrap();
        assert_eq!(data.headers, Some(vec!["a".to_string(), "b".to_string()]));
        assert_eq!(data.rows, vec![vec!["1".to_string(), "2".to_string()]]);
    }

    // Goal: empty and multi-character separators are rejected instead of
    // silently falling back to ',' or to the first character.
    #[test]
    fn empty_separator_is_rejected() {
        let mut parser = CsvParser {
            separator: String::new(),
            no_header: false,
            skip_header: false,
        };
        let err = parser
            .parse(Box::new(Cursor::new(b"a,b\n1,2\n".to_vec())))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn multi_char_separator_is_rejected() {
        let mut parser = CsvParser {
            separator: "ab".to_string(),
            no_header: false,
            skip_header: false,
        };
        let err = parser
            .parse(Box::new(Cursor::new(b"a,b\n1,2\n".to_vec())))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}

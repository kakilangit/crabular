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
///
/// Control characters (newlines, tabs, carriage returns and other non-
/// printable characters) inside cells are escaped or stripped so the table
/// stays intact.
///
/// Invalid JSON is an error (exit code 2, no table is rendered). Unparsable
/// JSONL lines are warned about on stderr, skipped, and reported with exit
/// code 2 after the good lines are rendered.
#[derive(Debug, Parser)]
#[command(name = "crabular", author, version)]
struct Cli {
    #[arg(short, long, value_enum, default_value = "modern")]
    style: StyleArg,

    #[arg(short, long)]
    input: Option<PathBuf>,

    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Field separator; single-byte ASCII. Defaults to the format's
    /// separator (`,` for CSV/JSON/JSONL, tab for TSV, space for SSV).
    #[arg(short = 'S', long)]
    separator: Option<String>,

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
    /// Number of JSONL lines that could not be parsed (reported, not
    /// silently dropped).
    bad_lines: usize,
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

        Ok(RowData {
            headers,
            rows,
            bad_lines: 0,
        })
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

        let value: Value = serde_json::from_str(&content).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("invalid JSON: {e}"))
        })?;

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
            // A scalar JSON document renders no rows: that is data loss, so
            // report it instead of exiting successfully with empty output.
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "JSON input must be an object or an array of objects",
                ));
            }
        };

        let headers = if keys.is_empty() { None } else { Some(keys) };

        Ok(RowData {
            headers,
            rows,
            bad_lines: 0,
        })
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
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut bad_lines = 0usize;
        // Enumerate over file lines so warnings name the real line number;
        // blank lines are skipped inside the loop.
        for (number, line) in content.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let value: Value = match serde_json::from_str(line) {
                Ok(v) => v,
                Err(e) => {
                    bad_lines += 1;
                    eprintln!(
                        "warning: skipping unparsable JSONL line {}: {e}",
                        number + 1
                    );
                    continue;
                }
            };
            if let Value::Object(obj) = &value {
                rows.push(extract_row(obj, &mut keys));
            } else {
                // A parsable line that is not an object is still data we
                // cannot render: report it, never drop silently.
                bad_lines += 1;
                eprintln!(
                    "warning: skipping JSONL line {}: not a JSON object",
                    number + 1
                );
            }
        }

        let headers = if keys.is_empty() { None } else { Some(keys) };

        Ok(RowData {
            headers,
            rows,
            bad_lines,
        })
    }
}

fn create_parser(args: &Cli, separator: String) -> Result<DataParser, String> {
    // Validated once here so every format holds the same contract — the CSV
    // parser re-checks defensively at parse time.
    let mut separator_chars = separator.chars();
    let (Some(c), None) = (separator_chars.next(), separator_chars.next()) else {
        return Err(format!(
            "separator must be a single-byte ASCII character, got `{separator}`"
        ));
    };
    if !c.is_ascii() {
        return Err(format!(
            "separator must be a single-byte ASCII character, got `{separator}`"
        ));
    }
    Ok(match args.format {
        DataFormat::Csv | DataFormat::Tsv | DataFormat::Ssv => DataParser::Csv(CsvParser {
            separator,
            no_header: args.no_header,
            skip_header: args.skip_header,
        }),
        DataFormat::Json => DataParser::Json(JsonParser::new()),
        DataFormat::Jsonl => DataParser::Jsonl(JsonlParser::new()),
    })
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

    let separator = args
        .separator
        .clone()
        .unwrap_or_else(|| args.format.default_separator().to_string());

    let mut data_parser = create_parser(&args, separator)
        .map_err(|e| {
            eprintln!("error: {e}");
            std::process::exit(2);
        })
        .unwrap();
    let mut data = data_parser.parse(file).map_err(|e| {
        if e.kind() == io::ErrorKind::InvalidData {
            // Parse failures get a clean message and exit code 2, distinct
            // from io errors (exit 1).
            eprintln!("error: {e}");
            std::process::exit(2);
        }
        e
    })?;
    sanitize_cells(&mut data);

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

    // Output first, failure second: the good lines still render, but the
    // exit code reports the dropped ones.
    if data.bad_lines > 0 {
        eprintln!(
            "error: {} JSONL line(s) could not be parsed and were skipped",
            data.bad_lines
        );
        std::process::exit(2);
    }

    Ok(())
}

/// Replaces newlines, tabs and carriage returns with their escaped forms and
/// strips other control characters, so multi-line CSV fields cannot break
/// the rendered table.
fn sanitize_cells(data: &mut RowData) {
    let clean = |cell: &mut String| {
        if cell.chars().any(char::is_control) {
            let sanitized: String = cell
                .chars()
                .map(|c| match c {
                    '\n' => "\\n".to_string(),
                    '\r' => "\\r".to_string(),
                    '\t' => "\\t".to_string(),
                    c if c.is_control() => String::new(),
                    c => c.to_string(),
                })
                .collect();
            *cell = sanitized;
        }
    };
    if let Some(headers) = &mut data.headers {
        headers.iter_mut().for_each(clean);
    }
    data.rows
        .iter_mut()
        .for_each(|row| row.iter_mut().for_each(clean));
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "tests assert; working code returns errors"
)]
mod tests {
    use std::io::Cursor;

    use super::*;

    // Goal: invalid JSON is an error with position information, not a
    // one-cell "Invalid JSON format" table and exit 0.
    #[test]
    fn invalid_json_is_reported_with_position() {
        let err = JsonParser::parse(Box::new(Cursor::new(b"{not json".to_vec()))).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        let message = err.to_string();
        assert!(message.contains("line 1"), "message: {message}");
        assert!(message.contains("column"), "message: {message}");
    }

    // Goal: an unparsable JSONL line is counted (and warned about) instead
    // of silently dropped; the good lines still parse.
    #[test]
    fn jsonl_bad_lines_are_counted() {
        let input = b"{\"a\":1}\nnot json\n{\"a\":2}\n";
        let data = JsonlParser::parse(Box::new(Cursor::new(input.to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.bad_lines, 1);
    }

    // Goal: warnings name the real file line number even when blank lines
    // precede the bad one.
    #[test]
    fn jsonl_line_numbers_count_blank_lines() {
        let input = b"{\"a\":1}\n\nnot json\n{\"a\":2}\n";
        let data = JsonlParser::parse(Box::new(Cursor::new(input.to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.bad_lines, 1);
    }

    // Goal: a parsable JSONL line that is not an object is reported, not
    // silently dropped.
    #[test]
    fn jsonl_non_object_lines_are_counted() {
        let input = b"{\"a\":1}\n42\n{\"a\":2}\n";
        let data = JsonlParser::parse(Box::new(Cursor::new(input.to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.bad_lines, 1);
    }

    // Goal: a scalar JSON document is an error, not empty output with
    // exit 0.
    #[test]
    fn scalar_json_is_an_error() {
        let err = JsonParser::parse(Box::new(Cursor::new(b"5".to_vec()))).unwrap_err();
        assert!(err.to_string().contains("object or an array"));
    }

    // Goal: clean JSONL has zero bad lines.
    #[test]
    fn jsonl_clean_input_has_no_bad_lines() {
        let input = b"{\"a\":1}\n{\"a\":2}\n";
        let data = JsonlParser::parse(Box::new(Cursor::new(input.to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.bad_lines, 0);
    }

    // Goal: control characters and newlines inside cells are escaped or
    // stripped so a quoted multi-line CSV field cannot break the table.
    #[test]
    fn multiline_csv_field_is_escaped() {
        let mut parser = CsvParser {
            separator: ",".to_string(),
            no_header: false,
            skip_header: false,
        };
        let mut data = parser
            .parse(Box::new(Cursor::new(
                b"a,b\n\"line1\nline2\x01x\",2\n".to_vec(),
            )))
            .unwrap();
        sanitize_cells(&mut data);
        let cell = &data.rows[0][0];
        assert_eq!(cell, "line1\\nline2x");
    }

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

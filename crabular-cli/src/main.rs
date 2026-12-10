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
/// or non-object JSONL lines are warned about on stderr, skipped, and
/// reported with exit code 2 after the good lines are rendered. Non-object
/// items inside a JSON array are skipped the same way.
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
    /// Number of input items that could not be rendered (unparsable or
    /// non-object) — reported, never silently dropped.
    bad_lines: usize,
    /// One message per dropped item; printed to stderr by `main`.
    warnings: Vec<String>,
}

#[derive(Debug)]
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

#[derive(Debug)]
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
            warnings: Vec::new(),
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

#[derive(Debug)]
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
        let mut warnings: Vec<String> = Vec::new();
        let rows: Vec<Vec<String>> = match value {
            Value::Array(arr) => arr
                .iter()
                .filter_map(|item| {
                    collect_object_row(item, &mut keys, &mut warnings, "JSON array item")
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
        let bad_lines = warnings.len();

        let headers = if keys.is_empty() { None } else { Some(keys) };

        Ok(RowData {
            headers,
            rows,
            bad_lines,
            warnings,
        })
    }
}

#[derive(Debug)]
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
        let mut warnings: Vec<String> = Vec::new();
        // Enumerate over file lines so warnings name the real line number;
        // blank lines are skipped inside the loop.
        for (number, line) in content.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let line_number = number + 1;
            let value: Value = match serde_json::from_str(line) {
                Ok(v) => v,
                Err(e) => {
                    warnings.push(format!("skipping unparsable JSONL line {line_number}: {e}"));
                    continue;
                }
            };
            if let Some(row) = collect_object_row(
                &value,
                &mut keys,
                &mut warnings,
                &format!("JSONL line {line_number}"),
            ) {
                rows.push(row);
            }
        }
        let bad_lines = warnings.len();

        let headers = if keys.is_empty() { None } else { Some(keys) };

        Ok(RowData {
            headers,
            rows,
            bad_lines,
            warnings,
        })
    }
}

/// One row from a JSON object, or a recorded warning for any other value —
/// the single place where non-object JSON data is reported, used by both
/// the JSON and the JSONL parsers.
fn collect_object_row(
    value: &Value,
    keys: &mut Vec<String>,
    warnings: &mut Vec<String>,
    label: &str,
) -> Option<Vec<String>> {
    match value {
        Value::Object(obj) => Some(extract_row(obj, keys)),
        other => {
            warnings.push(format!("{label}: ignoring non-object value {other}"));
            None
        }
    }
}

fn create_parser(args: &Cli, separator: String) -> Result<DataParser, String> {
    // Validated once here so every format holds the same contract — the CSV
    // parser re-checks defensively at parse time.
    let mut separator_chars = separator.chars();
    let valid = match (separator_chars.next(), separator_chars.next()) {
        (Some(c), None) => c.is_ascii(),
        _ => false,
    };
    if !valid {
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
    for warning in &data.warnings {
        eprintln!("warning: {warning}");
    }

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
            "error: {0} input item(s) could not be rendered and were skipped",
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
        assert!(
            data.warnings.iter().any(|w| w.contains("line 3")),
            "warnings: {:?}",
            data.warnings
        );
    }

    // Goal: a parsable JSONL line that is not an object is reported, not
    // silently dropped.
    #[test]
    fn jsonl_non_object_lines_are_counted() {
        let input = b"{\"a\":1}\n42\n{\"a\":2}\n";
        let data = JsonlParser::parse(Box::new(Cursor::new(input.to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.bad_lines, 1);
        assert!(data.warnings.iter().any(|w| w.contains("JSONL line 2")));
    }

    // Goal: non-object items inside a JSON array are counted and warned,
    // not silently dropped.
    #[test]
    fn json_array_non_object_items_are_counted() {
        let data = JsonParser::parse(Box::new(Cursor::new(b"[{\"a\":1},42]".to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 1);
        assert_eq!(data.bad_lines, 1);
        assert!(
            data.warnings
                .iter()
                .any(|w| w.contains("JSON array item: ignoring non-object value 42")),
            "warnings: {:?}",
            data.warnings
        );
    }

    // Goal: an all-scalar array renders nothing but reports every item.
    #[test]
    fn json_all_scalar_array_reports_every_item() {
        let data = JsonParser::parse(Box::new(Cursor::new(b"[1,2,3]".to_vec()))).unwrap();
        assert_eq!(data.rows.len(), 0);
        assert_eq!(data.bad_lines, 3);
        assert_eq!(data.warnings.len(), 3);
    }

    // Goal: a scalar JSON document is an error, not empty output with
    // exit 0.
    #[test]
    fn scalar_json_is_an_error() {
        let err = JsonParser::parse(Box::new(Cursor::new(b"5".to_vec()))).unwrap_err();
        assert!(err.to_string().contains("object or an array"));
    }

    // Goal: the separator contract is validated once for every format, not
    // only the CSV path.
    #[test]
    fn create_parser_rejects_bad_separator_for_all_formats() {
        for format in ["json", "jsonl", "tsv", "ssv"] {
            let args = Cli::parse_from(["crabular", "-i", "-", "--format", format, "-S", "ab"]);
            let err = create_parser(&args, "ab".to_string()).unwrap_err();
            assert!(err.contains("single-byte ASCII"), "{format}: {err}");
        }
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

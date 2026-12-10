//! WebAssembly bindings for crabular
//!
//! This crate provides JavaScript bindings for the crabular ASCII table library,
//! enabling browser and Node.js usage.

use core::cell::RefCell;
use core::str::FromStr;

use crabular::{Alignment, Padding, Table, TableBuilder, TableStyle, VerticalAlignment};
use js_sys::Array;
use wasm_bindgen::prelude::*;

/// WASM-friendly table builder for JavaScript
#[derive(Debug)]
#[wasm_bindgen]
pub struct JsTable {
    builder: RefCell<TableBuilder>,
}

/// A built table that can be manipulated
#[derive(Debug)]
#[wasm_bindgen]
pub struct JsTableObject {
    table: RefCell<Table>,
}

impl Default for JsTable {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl JsTable {
    /// Create a new table builder
    #[must_use]
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            builder: RefCell::new(TableBuilder::new()),
        }
    }

    /// Set the table style
    ///
    /// # Errors
    /// Returns the [`crabular::UnknownVariant`] message when `style` names
    /// no variant — no silent Classic fallback.
    #[wasm_bindgen(js_name = style)]
    pub fn set_style(&self, style: &str) -> Result<(), String> {
        let table_style = parse_style(style)?;
        let builder = self.builder.take();
        let new_builder = builder.style(table_style);
        self.builder.replace(new_builder);
        Ok(())
    }

    /// Add a header row
    #[wasm_bindgen(js_name = header)]
    pub fn set_header(&self, headers: &Array) {
        let headers_vec = array_to_strings(headers);
        let builder = self.builder.take();
        let new_builder = builder.header(headers_vec);
        self.builder.replace(new_builder);
    }

    /// Add a data row
    #[wasm_bindgen(js_name = row)]
    pub fn add_row(&self, row: &Array) {
        let row_vec = array_to_strings(row);
        let builder = self.builder.take();
        let new_builder = builder.row(row_vec);
        self.builder.replace(new_builder);
    }

    /// Add multiple rows at once
    #[wasm_bindgen(js_name = rows)]
    pub fn add_rows(&self, rows: &Array) {
        let mut builder = self.builder.take();
        for row in rows.iter() {
            if let Ok(arr) = row.dyn_into::<Array>() {
                let row_vec = array_to_strings(&arr);
                builder = builder.row(row_vec);
            }
        }
        self.builder.replace(builder);
    }

    /// Set alignment for a specific column
    ///
    /// # Errors
    /// Returns a message when `alignment` names no variant, or when
    /// `column` is beyond the table's current column count (the builder
    /// vectors are never resized from JavaScript).
    #[wasm_bindgen(js_name = align)]
    pub fn set_align(&self, column: usize, alignment: &str) -> Result<(), String> {
        let align = parse_alignment(alignment)?;
        validate_column(column, self.builder.borrow().cols())?;
        let builder = self.builder.take();
        let new_builder = builder.align(column, align);
        self.builder.replace(new_builder);
        Ok(())
    }

    /// Set vertical alignment for all cells
    ///
    /// # Errors
    /// Returns the parse message when `alignment` names no variant.
    #[wasm_bindgen(js_name = valign)]
    pub fn set_valign(&self, alignment: &str) -> Result<(), String> {
        let valign = parse_vertical_alignment(alignment)?;
        let builder = self.builder.take();
        let new_builder = builder.valign(valign);
        self.builder.replace(new_builder);
        Ok(())
    }

    /// Set cell padding
    ///
    /// # Errors
    /// Returns a message when a value exceeds [`MAX_LAYOUT_VALUE`] — the
    /// render arithmetic would overflow on wasm32 (usize = u32).
    #[wasm_bindgen(js_name = padding)]
    pub fn set_padding(&self, left: usize, right: usize) -> Result<(), String> {
        for (which, value) in [("left", left), ("right", right)] {
            validate_layout_value(value, which)?;
        }
        let builder = self.builder.take();
        let new_builder = builder.padding(Padding::new(left, right));
        self.builder.replace(new_builder);
        Ok(())
    }

    /// Set column spacing
    ///
    /// # Errors
    /// Returns a message when `spacing` exceeds [`MAX_LAYOUT_VALUE`] — the
    /// render arithmetic would overflow on wasm32 (usize = u32).
    #[wasm_bindgen(js_name = spacing)]
    pub fn set_spacing(&self, spacing: usize) -> Result<(), String> {
        validate_layout_value(spacing, "spacing")?;
        let builder = self.builder.take();
        let new_builder = builder.spacing(spacing);
        self.builder.replace(new_builder);
        Ok(())
    }

    /// Render the table to a string. The builder state is kept: rendering
    /// is non-destructive, so the table can be rendered again after more
    /// rows are added, or built into a [`JsTableObject`].
    #[wasm_bindgen]
    pub fn render(&self) -> String {
        self.builder.borrow().clone().render()
    }

    /// Build and return the table object. The builder state is kept, so the
    /// table can still be extended and rebuilt.
    #[wasm_bindgen(js_name = build)]
    pub fn build_table(&self) -> JsTableObject {
        JsTableObject {
            table: RefCell::new(self.builder.borrow().clone().build()),
        }
    }
}

#[wasm_bindgen]
impl JsTableObject {
    /// Get the number of rows
    #[wasm_bindgen(getter)]
    pub fn len(&self) -> usize {
        self.table.borrow().len()
    }

    /// Check if the table is empty
    #[wasm_bindgen(getter, js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.table.borrow().is_empty()
    }

    /// Get the number of columns
    #[wasm_bindgen(getter)]
    pub fn cols(&self) -> usize {
        self.table.borrow().cols()
    }

    /// Add a row to the table
    #[wasm_bindgen(js_name = addRow)]
    pub fn add_row(&self, row: &Array) {
        let row_vec = array_to_strings(row);
        self.table.borrow_mut().add_row(row_vec);
    }

    /// Sort by a column (ascending)
    ///
    /// # Errors
    /// Returns a message when `column` is beyond the table's column count.
    #[wasm_bindgen]
    pub fn sort(&self, column: usize) -> Result<(), String> {
        validate_column(column, self.table.borrow().cols())?;
        self.table.borrow_mut().sort(column);
        Ok(())
    }

    /// Sort by a column (descending)
    ///
    /// # Errors
    /// Returns a message when `column` is beyond the table's column count.
    #[wasm_bindgen(js_name = sortDesc)]
    pub fn sort_desc(&self, column: usize) -> Result<(), String> {
        validate_column(column, self.table.borrow().cols())?;
        self.table.borrow_mut().sort_desc(column);
        Ok(())
    }

    /// Sort by a column numerically (ascending)
    ///
    /// # Errors
    /// Returns a message when `column` is beyond the table's column count.
    #[wasm_bindgen(js_name = sortNum)]
    pub fn sort_num(&self, column: usize) -> Result<(), String> {
        validate_column(column, self.table.borrow().cols())?;
        self.table.borrow_mut().sort_num(column);
        Ok(())
    }

    /// Sort by a column numerically (descending)
    ///
    /// # Errors
    /// Returns a message when `column` is beyond the table's column count.
    #[wasm_bindgen(js_name = sortNumDesc)]
    pub fn sort_num_desc(&self, column: usize) -> Result<(), String> {
        validate_column(column, self.table.borrow().cols())?;
        self.table.borrow_mut().sort_num_desc(column);
        Ok(())
    }

    /// Filter rows by exact column match
    ///
    /// # Errors
    /// Returns a message when `column` is beyond the table's column count.
    #[wasm_bindgen(js_name = filterEq)]
    pub fn filter_eq(&self, column: usize, value: &str) -> Result<(), String> {
        validate_column(column, self.table.borrow().cols())?;
        self.table.borrow_mut().filter_eq(column, value);
        Ok(())
    }

    /// Filter rows where column contains substring
    ///
    /// # Errors
    /// Returns a message when `column` is beyond the table's column count.
    #[wasm_bindgen(js_name = filterHas)]
    pub fn filter_has(&self, column: usize, substring: &str) -> Result<(), String> {
        validate_column(column, self.table.borrow().cols())?;
        self.table.borrow_mut().filter_has(column, substring);
        Ok(())
    }

    /// Render the table to a string
    #[wasm_bindgen]
    pub fn render(&self) -> String {
        self.table.borrow().render()
    }

    /// Render to a string (for JavaScript's toString)
    #[wasm_bindgen(js_name = toString)]
    pub fn to_string_js(&self) -> String {
        self.table.borrow().render()
    }
}

/// Convenience function to create and render a table in one call
///
/// # Errors
/// Returns the parse message when `style` is `Some` and names no variant —
/// no silent Classic fallback.
#[wasm_bindgen(js_name = createTable)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "wasm-bindgen requires the Option<String> by value"
)]
pub fn create_table(data: &Array, style: Option<String>) -> Result<String, String> {
    let table_style = match style.as_deref() {
        Some(s) => parse_style(s)?,
        None => TableStyle::Classic,
    };

    let mut builder = TableBuilder::new().style(table_style);

    let mut iter = data.iter();
    if let Some(first_row) = iter.next()
        && let Ok(arr) = first_row.dyn_into::<Array>()
    {
        let row_vec = array_to_strings(&arr);
        builder = builder.header(row_vec);
    }

    for row in iter {
        if let Ok(arr) = row.dyn_into::<Array>() {
            let row_vec = array_to_strings(&arr);
            builder = builder.row(row_vec);
        }
    }

    Ok(builder.render())
}

/// Render a simple table from rows
///
/// # Errors
/// Returns the parse message when `style` is `Some` and names no variant —
/// no silent Classic fallback.
#[wasm_bindgen(js_name = renderRows)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "wasm-bindgen requires the Option<String> by value"
)]
pub fn render_rows(rows: &Array, style: Option<String>) -> Result<String, String> {
    let table_style = match style.as_deref() {
        Some(s) => parse_style(s)?,
        None => TableStyle::Classic,
    };

    let mut builder = TableBuilder::new().style(table_style);

    for row in rows.iter() {
        if let Ok(arr) = row.dyn_into::<Array>() {
            let row_vec = array_to_strings(&arr);
            builder = builder.row(row_vec);
        }
    }

    Ok(builder.render())
}

fn parse_style(style: &str) -> Result<TableStyle, String> {
    TableStyle::from_str(style).map_err(|e| e.to_string())
}

fn parse_alignment(align: &str) -> Result<Alignment, String> {
    Alignment::from_str(align).map_err(|e| e.to_string())
}

fn parse_vertical_alignment(align: &str) -> Result<VerticalAlignment, String> {
    VerticalAlignment::from_str(align).map_err(|e| e.to_string())
}

fn validate_column(column: usize, cols: usize) -> Result<(), String> {
    if column < cols {
        Ok(())
    } else {
        Err(format!(
            "column index {column} out of range: the table has {cols} columns"
        ))
    }
}

/// Upper bound for JS-supplied padding and spacing. Terminal layouts need
/// single digits; the bound keeps the render arithmetic from overflowing on
/// wasm32 (usize = u32) for any table whose output fits wasm32 memory.
const MAX_LAYOUT_VALUE: usize = 10_000;

fn validate_layout_value(value: usize, name: &str) -> Result<(), String> {
    if value <= MAX_LAYOUT_VALUE {
        Ok(())
    } else {
        Err(format!(
            "{name} {value} exceeds the maximum of {MAX_LAYOUT_VALUE}"
        ))
    }
}

/// Copies the JS array's string entries into owned Rust strings.
///
/// The rows are rebuilt with owned `String`s inside the table, so nothing
/// borrows from this vector and nothing is leaked — the previous
/// `Box::leak` version grew without bound in long-running JS hosts.
fn array_to_strings(arr: &Array) -> Vec<String> {
    arr.iter().filter_map(|val| val.as_string()).collect()
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "tests assert; working code returns errors"
)]
mod tests {
    use crabular::{Alignment, TableStyle, VerticalAlignment};

    use crate::{parse_alignment, parse_style, parse_vertical_alignment};

    #[test]
    fn test_parse_style() {
        assert_eq!(parse_style("classic"), Ok(TableStyle::Classic));
        assert_eq!(parse_style("modern"), Ok(TableStyle::Modern));
        assert_eq!(parse_style("MARKDOWN"), Ok(TableStyle::Markdown));
        // No silent Classic fallback: unknown names error.
        assert!(parse_style("unknown").is_err());
    }

    #[test]
    fn test_parse_alignment() {
        assert_eq!(parse_alignment("left"), Ok(Alignment::Left));
        assert_eq!(parse_alignment("center"), Ok(Alignment::Center));
        assert_eq!(parse_alignment("right"), Ok(Alignment::Right));
        assert!(parse_alignment("unknown").is_err());
    }

    #[test]
    fn test_parse_vertical_alignment() {
        assert_eq!(parse_vertical_alignment("top"), Ok(VerticalAlignment::Top));
        assert_eq!(
            parse_vertical_alignment("middle"),
            Ok(VerticalAlignment::Middle)
        );
        assert_eq!(
            parse_vertical_alignment("bottom"),
            Ok(VerticalAlignment::Bottom)
        );
        assert!(parse_vertical_alignment("unknown").is_err());
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "tests assert; working code returns errors"
)]
mod lifecycle_tests {

    use crate::JsTable;

    // js_sys::Array and error JsValues abort on a non-wasm host, so these
    // tests cover the pure validators and the non-array lifecycle paths.
    // Array paths (add_row & co.) are exercised by the wasm build check and
    // JS-side usage; their strings are owned end-to-end (no Box::leak).

    // Goal: render is non-destructive — two consecutive renders are equal
    // and builder state (padding, spacing) survives the render.
    #[test]
    fn render_twice_is_identical() {
        let js_table = JsTable::new();
        js_table.set_padding(2, 2).unwrap();
        js_table.set_spacing(3).unwrap();
        let first = js_table.render();
        let second = js_table.render();
        assert_eq!(first, second);
    }

    // Goal: build_table leaves the builder intact — the JsTable still
    // renders the same output and a second build produces an equal object.
    #[test]
    fn build_table_keeps_builder_usable() {
        let js_table = JsTable::new();
        js_table.set_padding(2, 2).unwrap();
        let object = js_table.build_table();
        let first = js_table.render();
        let object2 = js_table.build_table();
        assert_eq!(object.render(), object2.render());
        assert_eq!(first, js_table.render());
    }

    // Goal: an out-of-range column is rejected with a descriptive message
    // instead of resizing builder vectors unboundedly (set_align with
    // 4_000_000_000 used to abort the process).
    #[test]
    fn set_align_rejects_out_of_range_column() {
        let js_table = JsTable::new();
        let err = js_table.set_align(4_000_000_000, "right").unwrap_err();
        assert!(err.contains("4_000_000_000".replace('_', "").as_str()));
        assert!(err.contains("0 columns"));
    }

    // Goal: an unknown style is rejected instead of silently defaulting to
    // Classic.
    #[test]
    fn set_style_rejects_unknown_style() {
        let js_table = JsTable::new();
        let err = js_table.set_style("nope").unwrap_err();
        assert!(err.contains("TableStyle"));
        assert!(err.contains("nope"));
    }

    // Goal: an unknown vertical alignment is rejected too.
    #[test]
    fn set_valign_rejects_unknown_alignment() {
        let js_table = JsTable::new();
        let err = js_table.set_valign("diagonal").unwrap_err();
        assert!(err.contains("VerticalAlignment"));
    }

    // Goal: valid inputs keep working through the validators.
    #[test]
    fn valid_style_and_valign_are_accepted() {
        let js_table = JsTable::new();
        js_table.set_style("modern").unwrap();
        js_table.set_valign("middle").unwrap();
        // A zero-column builder has no columns to align: rejected.
        assert!(js_table.set_align(0, "right").is_err());
        // The style took effect: render still succeeds.
        assert_eq!(js_table.render(), js_table.render());
    }

    // Goal: JS-supplied padding and spacing are bounded — unbounded values
    // overflowed the render arithmetic on wasm32 (usize = u32) and trapped.
    #[test]
    fn set_padding_and_spacing_reject_unbounded_values() {
        let js_table = JsTable::new();
        let err = js_table
            .set_padding(3_000_000_000, 3_000_000_000)
            .unwrap_err();
        assert!(err.contains("left 3000000000"));
        let err = js_table.set_padding(1, 3_000_000_000).unwrap_err();
        assert!(err.contains("right 3000000000"));
        let err = js_table.set_spacing(3_000_000_000).unwrap_err();
        assert!(err.contains("spacing 3000000000"));
        assert!(js_table.set_padding(1, 2).is_ok());
        assert!(js_table.set_spacing(4).is_ok());
        // The boundary itself: MAX_LAYOUT_VALUE accepted, one past rejected.
        assert!(js_table.set_padding(crate::MAX_LAYOUT_VALUE, 1).is_ok());
        assert!(
            js_table
                .set_padding(crate::MAX_LAYOUT_VALUE + 1, 1)
                .is_err()
        );
    }

    // Goal: the column validator itself is exact about the boundary.
    #[test]
    fn validate_column_bounds() {
        use crate::validate_column;
        assert!(validate_column(0, 1).is_ok());
        assert!(validate_column(2, 3).is_ok());
        assert!(validate_column(3, 3).is_err());
        assert!(validate_column(99, 1).is_err());
    }
}

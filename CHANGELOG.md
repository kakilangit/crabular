# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.1](https://github.com/kakilangit/crabular/compare/v0.8.0...v0.8.1) (2026-12-11)


### Bug Fixes

* **release:** run the publish job in the crates.io trusted-publisher environment ([#36](https://github.com/kakilangit/crabular/issues/36)) ([7d5ceeb](https://github.com/kakilangit/crabular/commit/7d5ceeb1bbdac12de59ffbf55a1d9c21bc743790))

## [0.8.0](https://github.com/kakilangit/crabular/compare/v0.7.0...v0.8.0) (2026-12-10)


### ⚠ BREAKING CHANGES

* **api:** Table::spacing is now Table::set_spacing (a &mut self setter should not read like a getter). TableBuilder::spacing and the wasm set_spacing keep their names.
* **cli:** --separator is now optional (absent = format default, so a literal comma is a real separator); invalid JSON exits 2 with the serde position instead of rendering an 'Invalid JSON format' table; unparsable JSONL lines warn with their line number and exit 2 after rendering the good lines; control characters and newlines in cells are escaped or stripped.
* **wasm:** wasm exports return Result<_, String> — set_style/set_align/set_valign and createTable/renderRows throw on unknown styles, column-taking methods throw on out-of-range indices, and JsTable::render/build_table no longer reset the builder.
* **api:** Table::print and TableBuilder::print return io::Result<()>; Table::insert_row and Row::insert return Result<(), IndexOutOfBounds> instead of panicking past the end; the string enums' FromStr::Err is UnknownVariant instead of (); Table, Row and Cell gained Debug, Table and Row gained Clone (Cell had Clone).
* **table:** WidthConstraint::Proportional now holds Percentage (1..=100); construct via Percentage::new(n)? instead of a bare u8.

### Bug Fixes

* **api:** consistent alignment spec, colspan-preserving truncate, panic-free print and insert ([#30](https://github.com/kakilangit/crabular/issues/30)) ([867848d](https://github.com/kakilangit/crabular/commit/867848d7a96c368074f40d445ff6f6b7c0db0020))
* **api:** rename Table::spacing to set_spacing, remove unbacked performance claims ([#33](https://github.com/kakilangit/crabular/issues/33)) ([d942fa8](https://github.com/kakilangit/crabular/commit/d942fa89754ab295fa13d09c841f6ac3242916b7))
* **cli:** report parse failures with exit code 2, escape control characters ([#32](https://github.com/kakilangit/crabular/issues/32)) ([4d1f4eb](https://github.com/kakilangit/crabular/commit/4d1f4eb57497d18cf76529bb7389693435490f5e))
* **lint:** house lint baseline, reject non-byte separators, total-order numeric sort ([#27](https://github.com/kakilangit/crabular/issues/27)) ([a8756e9](https://github.com/kakilangit/crabular/commit/a8756e9e0ed965f335f20e22f7954ac5eae44cb9))
* **table:** char-boundary truncate, fresh width cache, validated percentage constraints ([#29](https://github.com/kakilangit/crabular/issues/29)) ([618c868](https://github.com/kakilangit/crabular/commit/618c8681a6b053355680a04ff8bc1f6d0f5bbe87))
* **wasm:** own JS strings, non-destructive render/build, validated columns and styles ([#31](https://github.com/kakilangit/crabular/issues/31)) ([dd3daf7](https://github.com/kakilangit/crabular/commit/dd3daf7c12cffe2ab6710dc02f968f8bf46a4216))

## [0.7.0] - 2026-02-05

### Changed
- **crabular-wasm npm package renamed to `crabular`**
  - Package is now published as `crabular` on npm (was `crabular-wasm`)
  - Import: `import { JsTable } from 'crabular'` instead of `crabular-wasm`
  - Updated all JavaScript examples and documentation

### Fixed
- Release workflow now properly publishes to crates.io and npm
- Removed crabular-wasm from crates.io publishing (npm-only)
- Added npm verification step before GitHub release creation

## [0.6.0] - 2026-02-05

### Added
- **crabular-wasm** - New workspace member with WebAssembly bindings for JavaScript/TypeScript
  - `JsTable` builder class for fluent table construction
  - `JsTableObject` for built table manipulation
  - Support for all table styles: classic, modern, minimal, compact, markdown
  - Sorting, filtering, alignment controls accessible from JavaScript
  - Browser and Node.js examples in `crabular-wasm/examples/`

### Changed
- Replaced all `use super::*;` with explicit `crate::` imports throughout codebase
  - Improved code clarity and follows Rust best practices
  - No functional changes, purely internal refactoring

## [0.5.1] - 2026-02-04

### Fixed
- Markdown table rendering now uses a proper header separator row without top/bottom borders

## [0.5.0] - 2026-02-03

### Added
- `--truncate N` flag to limit cell content length with "..." suffix
- `Table::truncate(limit)` and `TableBuilder::truncate(limit)` methods
- Single JSON object support (arrays and objects both supported)
- Nested object/array serialization as JSON strings
- Static dispatch for data parsers (performance improvement)
- `--no-header` flag to treat all rows as data (no header row)
- `--skip-header` flag to skip first row and treat remaining as data
- Workspace configuration for shared package metadata

### Changed
- Replaced `--has-header` with clearer `--no-header` and `--skip-header` flags
- Improved CLI flag semantics for better user experience
- JSON parsers now serialize nested objects/arrays as compact JSON strings

### Performance
- Zero-copy truncate when disabled (default behavior)
- Static dispatch replaces dynamic trait objects

### Removed
- **BREAKING:** `--has-header` flag - use `--no-header` or `--skip-header` instead

## [0.4.0] - 2026-02-03

### Added
- `FromStr` implementation for `TableStyle` to parse style from string
- Separate `crabular-cli` crate with full CLI support using clap and csv

### Changed
- Use `core::` prefix for standard library types when available

### Changed
- Use `core::` prefix for standard library types when available

## [0.3.0] - 2026-01-30

### Added
- `Row::with_alignment(contents, alignment)` constructor for creating rows with specific alignment
- `From` trait implementations for `Row`: arrays, slices, `Vec<S>` where `S: AsRef<str>`

### Changed
- `Table::add_row()`, `set_headers()`, `row()`, `header()`, `insert_row()` now accept `Into<Row>`
- `TableBuilder::row()`, `header()`, `rows()` now accept `Into<Row>`
- Simpler API: `table.add_row(["a", "b"])` instead of `table.add_row(Row::from(&["a", "b"], Alignment::Left))`
- Use `core::` instead of `std::` for types available in both (future `no_std` compatibility)

### Removed
- **BREAKING:** `Row::from(contents, alignment)` constructor - use `Row::with_alignment(contents, alignment)` instead

## [0.2.0] - 2026-01-30

### Added

- `Display` trait implementation for zero-allocation printing
- `render_into()` method for allocation pooling with reusable buffers
- `render_cached()` method for repeated renders without recalculation
- `recalculate_widths()` method to force cache invalidation
- `Row::as_array<N>()` for fixed-size row access

### Changed

- Column widths are now cached internally using `RefCell` for better performance
- Numeric sorting now uses pre-parsing for 45-67% faster sort operations
- Render buffers are pre-allocated based on estimated output size

### Fixed

- Colspan rendering now correctly merges horizontal borders
- Junction characters properly reflect cell boundaries (┼, ┬, ┴, ─)

## [0.1.0] - 2026-01-28

### Added

- Core data structures: `Cell`, `Row`, `Table`
- Alignment support: `Left`, `Center`, `Right` per-cell and per-column
- Vertical alignment: `Top`, `Middle`, `Bottom` for multi-line cells
- Table styles: `Classic`, `Modern`, `Minimal`, `Compact`, `Markdown`
- Width constraints: `Fixed`, `Min`, `Max`, `Proportional`, `Wrap`
- Multi-line cell support with automatic word wrapping
- `TableBuilder` for fluent API table construction
- Column operations: `add_column`, `insert_column`, `remove_column`
- Cell spanning (colspan) via `Cell::set_span()`
- Sorting: `sort`, `sort_desc`, `sort_num`, `sort_num_desc`, `sort_by`
- Filtering: `filter_eq`, `filter_col`, `filter_has`, `filtered`
- `Padding` struct for configurable cell padding
- Zero external dependencies
- `#![forbid(unsafe_code)]` for safe Rust guarantee
- Strict clippy lints (pedantic, no panic/unwrap/expect)

[0.1.0]: https://github.com/kakilangit/crabular/releases/tag/v0.1.0
[0.2.0]: https://github.com/kakilangit/crabular/releases/tag/v0.2.0
[0.3.0]: https://github.com/kakilangit/crabular/releases/tag/v0.3.0
[0.4.0]: https://github.com/kakilangit/crabular/releases/tag/v0.4.0
[0.5.0]: https://github.com/kakilangit/crabular/releases/tag/v0.5.0
[0.5.1]: https://github.com/kakilangit/crabular/releases/tag/v0.5.1
[0.6.0]: https://github.com/kakilangit/crabular/releases/tag/v0.6.0
[0.7.0]: https://github.com/kakilangit/crabular/releases/tag/v0.7.0

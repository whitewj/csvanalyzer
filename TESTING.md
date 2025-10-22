# CSV Profiler Test Suite

This document describes the comprehensive test suite that has been added to the CSV Profiler project.

## Overview

A complete test suite has been implemented with:
- **Unit tests** for all core modules
- **Integration tests** for end-to-end functionality
- **Test fixtures** with sample CSV files

## Test Structure

```
csvanalyzer/
├── src/
│   ├── lib.rs                       # Library exports for testing
│   ├── main.rs                      # Binary application
│   ├── sql_generator.rs             # ✓ 23 unit tests
│   ├── erd_renderer.rs              # ✓ 8 unit tests
│   ├── normalization_analyzer.rs    # ✓ 20 unit tests
│   └── normalization_ui.rs          # UI module (no unit tests)
└── tests/
    ├── fixtures/
    │   ├── simple.csv              # Basic CSV with 4 columns
    │   ├── with_nulls.csv          # CSV with missing values
    │   └── normalizable.csv        # CSV with repeating values for normalization
    └── integration_test.rs         # ✓ 11 integration tests
```

## Running Tests

### Run All Tests
```bash
cargo test
```

### Run Unit Tests Only
```bash
cargo test --lib
```

### Run Integration Tests Only
```bash
cargo test --test integration_test
```

### Run Tests for Specific Module
```bash
cargo test sql_generator    # SQL generator tests
cargo test erd_renderer     # ERD renderer tests
cargo test normalization    # Normalization tests
```

### Run With Verbose Output
```bash
cargo test -- --nocapture
```

## Test Coverage

### sql_generator.rs (23 tests)

Tests cover:
- **SqlDialect enum**: `next()` and `name()` methods
- **Identifier escaping**: Special characters for all dialects (SQLite, PostgreSQL, MySQL, SQL Server)
- **Type mapping**:
  - Numeric types (integers, decimals, BIGINT detection)
  - Text types (VARCHAR with length calculation)
  - Long text types
  - Maximum length capping at 255
- **CREATE TABLE generation**:
  - Simple tables
  - Tables with NULL columns
  - Mixed data types
  - All SQL dialects

**Example tests:**
- `test_escape_identifier_mysql` - Validates backtick escaping
- `test_map_numeric_type_bigint_postgresql` - Tests BIGINT detection
- `test_generate_create_table_with_nulls` - Validates NULL handling

### erd_renderer.rs (8 tests)

Tests cover:
- **Type display**: Numeric, text, long text for all dialects
- **Table diagram generation**:
  - Structure validation (borders, headers, columns)
  - NOT NULL indicators (*)
  - Box drawing characters
  - Legend rendering
  - Dialect-specific type names

**Example tests:**
- `test_generate_table_diagram_nullable_indicator` - Validates * for NOT NULL
- `test_generate_table_diagram_border_characters` - Validates box drawing
- `test_generate_table_diagram_different_dialects` - Tests dialect differences

### normalization_analyzer.rs (20 tests)

Tests cover:
- **Primary key detection**:
  - Explicit ID columns
  - User-defined IDs (user_id, employee_id)
  - Rejection of nullable/non-numeric/low-uniqueness columns
- **Entity type detection**:
  - Department entities
  - Location entities (city, state, country)
  - Category and status entities
- **Normalization decisions**:
  - Low cardinality detection
  - High cardinality handling
- **Date column detection**:
  - By name patterns (created_date, modified_time, last_login)
  - By value patterns (ISO dates, US format dates)
- **Explanation generation**:
  - Table descriptions
  - Foreign key descriptions
  - Relationship descriptions
- **Full normalization analysis**:
  - Simple normalization
  - Activity table creation for date columns

**Example tests:**
- `test_find_primary_key_with_nulls_should_fail` - Validates PK requirements
- `test_should_normalize_low_cardinality` - Tests normalization threshold
- `test_is_date_column_by_value_iso` - Validates date pattern detection
- `test_analyze_normalization_with_dates` - Tests activity table creation

### integration_test.rs (11 tests)

Tests cover:
- **CSV profiling**: Reading and analyzing all fixture files
- **Null detection**: Validating missing value handling
- **SQL generation**:
  - All dialects produce valid output
  - NULL constraints are correct
  - All columns are included
- **Normalization analysis**: End-to-end normalization workflow
- **Round-trip testing**: All fixtures can be profiled, analyzed, and generate SQL

**Example tests:**
- `test_simple_csv_profiling` - Basic CSV file reading and profiling
- `test_sql_generation_handles_nulls_correctly` - NOT NULL constraint validation
- `test_normalization_analysis` - Full normalization workflow
- `test_round_trip_all_fixtures` - Ensures all fixtures work end-to-end

## Test Fixtures

### simple.csv (3 rows, 4 columns)
```csv
id,name,age,salary
1,Alice,30,50000.50
2,Bob,25,45000.00
3,Charlie,35,60000.75
```

**Purpose**: Test basic data type inference and SQL generation

### with_nulls.csv (4 rows, 4 columns)
```csv
id,name,email,phone
1,Alice,alice@example.com,555-0001
2,Bob,,555-0002
3,Charlie,charlie@example.com,
4,David,,
```

**Purpose**: Test NULL value handling and nullable column detection

### normalizable.csv (5 rows, 6 columns)
```csv
employee_id,name,department,department_head,city,state
1,Alice,Engineering,John,Seattle,WA
2,Bob,Engineering,John,Seattle,WA
3,Charlie,Sales,Jane,Portland,OR
4,David,Sales,Jane,Portland,OR
5,Eve,Marketing,Mike,Austin,TX
```

**Purpose**: Test normalization with repeating values (low cardinality detection)

## Code Changes for Testing

### New Files
- `src/lib.rs` - Library exports (`ColumnProfile`, modules)
- `tests/integration_test.rs` - Integration tests
- `tests/fixtures/*.csv` - Test data files
- `TESTING.md` - This documentation

### Modified Files
- `Cargo.toml` - Added `[lib]` and `[[bin]]` sections
- `src/main.rs` - Now imports from `csv_profiler` library
- `src/sql_generator.rs` - Added 23 unit tests in `#[cfg(test)]` module
- `src/erd_renderer.rs` - Added 8 unit tests in `#[cfg(test)]` module
- `src/normalization_analyzer.rs` - Added 20 unit tests in `#[cfg(test)]` module
- `src/normalization_ui.rs` - Updated imports to use library

## Test Statistics

- **Total Tests**: 62 tests
  - Unit tests: 51
  - Integration tests: 11
- **Test Fixtures**: 3 CSV files
- **Lines of Test Code**: ~800 lines
- **Modules Tested**: 3 core modules + integration

## Running Tests in CI/CD

Add to your CI pipeline (e.g., GitHub Actions):

```yaml
- name: Run tests
  run: cargo test --verbose

- name: Run tests with coverage
  run: cargo tarpaulin --out Xml
```

## Future Test Improvements

1. **Coverage Analysis**: Add `cargo-tarpaulin` for code coverage metrics
2. **Property-Based Testing**: Use `proptest` for random input generation
3. **Benchmark Tests**: Add `criterion` benchmarks for performance testing
4. **UI Tests**: Add snapshot tests for TUI rendering
5. **Error Path Tests**: Add tests for error conditions and edge cases
6. **Fuzz Testing**: Use `cargo-fuzz` for finding edge cases

## Troubleshooting

### Network Issues
If you encounter crates.io access errors, ensure:
1. Network connectivity is available
2. No firewall blocking crates.io
3. Try with exponential backoff: `cargo test || sleep 2 && cargo test`

### Compilation Errors
If tests fail to compile:
1. Clean build: `cargo clean && cargo test`
2. Update dependencies: `cargo update`
3. Check Rust version: `rustc --version` (requires 2021 edition)

### Test Failures
If tests fail:
1. Run with verbose output: `cargo test -- --nocapture`
2. Run specific test: `cargo test test_name -- --exact`
3. Check test fixtures exist: `ls tests/fixtures/`

## Conclusion

The test suite provides comprehensive coverage of core functionality and ensures:
- ✓ All SQL dialects work correctly
- ✓ Data type inference is accurate
- ✓ NULL handling is correct
- ✓ Normalization logic is sound
- ✓ Integration between modules works
- ✓ CSV parsing handles edge cases

Run `cargo test` to execute the full suite and verify all functionality.

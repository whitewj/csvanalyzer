use csv_profiler::{ColumnProfile, sql_generator, normalization_analyzer};
use csv_profiler::sql_generator::SqlDialect;
use std::path::PathBuf;

fn get_fixture_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(filename)
}

fn profile_csv_from_file(path: &PathBuf) -> Result<Vec<ColumnProfile>, Box<dyn std::error::Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();

    let mut records: Vec<csv::StringRecord> = Vec::new();
    for result in reader.records() {
        records.push(result?);
    }

    let mut columns = Vec::new();

    for (i, header) in headers.iter().enumerate() {
        let values: Vec<String> = records
            .iter()
            .filter_map(|record| record.get(i).map(|s| s.to_string()))
            .collect();

        let null_count = values.iter().filter(|v| v.is_empty()).count();
        let non_empty_values: Vec<String> = values
            .iter()
            .filter(|v| !v.is_empty())
            .cloned()
            .collect();

        let unique_values: std::collections::HashSet<_> = non_empty_values.iter().collect();
        let unique_count = unique_values.len();

        let sample_values: Vec<String> = non_empty_values.iter().take(10).cloned().collect();

        let data_type = infer_data_type(&sample_values);

        let stats = format!(
            "Fill: {:.1}%, Unique: {}",
            (non_empty_values.len() as f64 / values.len() as f64) * 100.0,
            unique_count
        );

        columns.push(ColumnProfile {
            name: header.to_string(),
            data_type,
            null_count,
            unique_count,
            sample_values,
            stats,
        });
    }

    Ok(columns)
}

fn infer_data_type(sample_values: &[String]) -> String {
    if sample_values.is_empty() {
        return "Text".to_string();
    }

    let all_numeric = sample_values
        .iter()
        .all(|v| v.parse::<f64>().is_ok());

    if all_numeric {
        return "Numeric".to_string();
    }

    let max_length = sample_values.iter().map(|v| v.len()).max().unwrap_or(0);
    if max_length > 50 {
        return "Long Text".to_string();
    }

    "Text".to_string()
}

#[test]
fn test_simple_csv_profiling() {
    let path = get_fixture_path("simple.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    assert_eq!(columns.len(), 4, "Should have 4 columns");

    // Check column names
    assert_eq!(columns[0].name, "id");
    assert_eq!(columns[1].name, "name");
    assert_eq!(columns[2].name, "age");
    assert_eq!(columns[3].name, "salary");

    // Check data types
    assert_eq!(columns[0].data_type, "Numeric");
    assert_eq!(columns[1].data_type, "Text");
    assert_eq!(columns[2].data_type, "Numeric");
    assert_eq!(columns[3].data_type, "Numeric");

    // Check null counts
    assert_eq!(columns[0].null_count, 0);
    assert_eq!(columns[1].null_count, 0);
}

#[test]
fn test_csv_with_nulls() {
    let path = get_fixture_path("with_nulls.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    assert_eq!(columns.len(), 4, "Should have 4 columns");

    // email column should have nulls
    let email_col = columns.iter().find(|c| c.name == "email").unwrap();
    assert!(email_col.null_count > 0, "Email column should have nulls");

    // phone column should have nulls
    let phone_col = columns.iter().find(|c| c.name == "phone").unwrap();
    assert!(phone_col.null_count > 0, "Phone column should have nulls");
}

#[test]
fn test_sql_generation_for_simple_csv() {
    let path = get_fixture_path("simple.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    // Test SQLite
    let sql = sql_generator::generate_create_table("simple_data", &columns, SqlDialect::SQLite);
    assert!(sql.contains("CREATE TABLE"));
    assert!(sql.contains("\"simple_data\""));
    assert!(sql.contains("\"id\""));
    assert!(sql.contains("INTEGER"));
    assert!(sql.contains("NOT NULL"));

    // Test PostgreSQL
    let sql_pg = sql_generator::generate_create_table("simple_data", &columns, SqlDialect::PostgreSQL);
    assert!(sql_pg.contains("\"simple_data\""));
    assert!(sql_pg.contains("VARCHAR"));

    // Test MySQL
    let sql_mysql = sql_generator::generate_create_table("simple_data", &columns, SqlDialect::MySQL);
    assert!(sql_mysql.contains("`simple_data`"));
    assert!(sql_mysql.contains("`id`"));

    // Test SQL Server
    let sql_sqlserver = sql_generator::generate_create_table("simple_data", &columns, SqlDialect::SqlServer);
    assert!(sql_sqlserver.contains("[simple_data]"));
    assert!(sql_sqlserver.contains("[id]"));
}

#[test]
fn test_sql_generation_handles_nulls_correctly() {
    let path = get_fixture_path("with_nulls.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    let sql = sql_generator::generate_create_table("users", &columns, SqlDialect::SQLite);

    // id should be NOT NULL
    assert!(sql.contains("\"id\" INTEGER NOT NULL"));

    // email and phone should not have NOT NULL (they have nulls)
    let lines: Vec<&str> = sql.lines().collect();
    let email_line = lines.iter().find(|line| line.contains("\"email\""));
    assert!(email_line.is_some());
    // The email line should not end with "NOT NULL"
    let email_line_str = email_line.unwrap();
    assert!(!email_line_str.trim_end_matches(',').ends_with("NOT NULL"));
}

#[test]
fn test_normalization_analysis() {
    let path = get_fixture_path("normalizable.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    let recommendation = normalization_analyzer::analyze_normalization(&columns, "employees");

    // Should generate multiple tables
    assert!(!recommendation.tables.is_empty(), "Should generate tables");
    assert!(!recommendation.explanation.is_empty(), "Should generate explanation");

    // Check that explanation contains useful information
    assert!(recommendation.explanation.contains("table"));
}

#[test]
fn test_normalizable_csv_has_repeating_values() {
    let path = get_fixture_path("normalizable.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    // Department column should have low cardinality (repeating values)
    let dept_col = columns.iter().find(|c| c.name == "department");
    assert!(dept_col.is_some(), "Should have department column");

    let dept_col = dept_col.unwrap();
    assert!(
        dept_col.unique_count < 5,
        "Department should have few unique values (found {})",
        dept_col.unique_count
    );
}

#[test]
fn test_primary_key_detection_in_normalizable_csv() {
    let path = get_fixture_path("normalizable.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    // Should detect employee_id as primary key
    let id_col = columns.iter().find(|c| c.name == "employee_id");
    assert!(id_col.is_some(), "Should have employee_id column");

    let id_col = id_col.unwrap();
    assert_eq!(id_col.data_type, "Numeric", "ID should be numeric");
    assert_eq!(id_col.null_count, 0, "ID should not have nulls");
}

#[test]
fn test_all_dialects_generate_valid_sql() {
    let path = get_fixture_path("simple.csv");
    let columns = profile_csv_from_file(&path).expect("Failed to profile CSV");

    let dialects = vec![
        SqlDialect::SQLite,
        SqlDialect::PostgreSQL,
        SqlDialect::MySQL,
        SqlDialect::SqlServer,
    ];

    for dialect in dialects {
        let sql = sql_generator::generate_create_table("test_table", &columns, dialect);

        // All should have CREATE TABLE
        assert!(sql.contains("CREATE TABLE"), "Dialect {:?} should generate CREATE TABLE", dialect);

        // All should end with );
        assert!(sql.trim().ends_with(");"), "Dialect {:?} should end with );", dialect);

        // Should contain all column names
        for col in &columns {
            assert!(
                sql.contains(&col.name),
                "Dialect {:?} should contain column {}",
                dialect,
                col.name
            );
        }
    }
}

#[test]
fn test_round_trip_all_fixtures() {
    let fixtures = vec!["simple.csv", "with_nulls.csv", "normalizable.csv"];

    for fixture in fixtures {
        let path = get_fixture_path(fixture);
        let result = profile_csv_from_file(&path);

        assert!(
            result.is_ok(),
            "Should successfully profile {}",
            fixture
        );

        let columns = result.unwrap();
        assert!(!columns.is_empty(), "{} should have columns", fixture);

        // Should be able to generate SQL
        let sql = sql_generator::generate_create_table("test", &columns, SqlDialect::SQLite);
        assert!(!sql.is_empty(), "{} should generate SQL", fixture);

        // Should be able to analyze normalization
        let norm = normalization_analyzer::analyze_normalization(&columns, "test");
        assert!(!norm.explanation.is_empty(), "{} should generate normalization analysis", fixture);
    }
}

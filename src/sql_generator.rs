use crate::ColumnProfile;

#[derive(Debug, Clone, Copy)]
pub enum SqlDialect {
    SQLite,
    PostgreSQL,
    MySQL,
    SqlServer,
}

impl SqlDialect {
    pub fn next(self) -> Self {
        match self {
            SqlDialect::SQLite => SqlDialect::PostgreSQL,
            SqlDialect::PostgreSQL => SqlDialect::MySQL,
            SqlDialect::MySQL => SqlDialect::SqlServer,
            SqlDialect::SqlServer => SqlDialect::SQLite,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            SqlDialect::SQLite => "SQLite",
            SqlDialect::PostgreSQL => "PostgreSQL",
            SqlDialect::MySQL => "MySQL",
            SqlDialect::SqlServer => "SQL Server",
        }
    }
}

pub fn generate_create_table(
    table_name: &str,
    columns: &[ColumnProfile],
    dialect: SqlDialect,
) -> String {
    let mut sql = String::new();
    
    sql.push_str(&format!("CREATE TABLE {} (\n", escape_identifier(table_name, dialect)));
    
    let column_definitions: Vec<String> = columns
        .iter()
        .map(|col| {
            let column_name = escape_identifier(&col.name, dialect);
            let sql_type = map_to_sql_type(&col.data_type, &col.sample_values, dialect);
            let nullable = if col.null_count > 0 { "" } else { " NOT NULL" };
            
            format!("    {}{}{}", column_name, sql_type, nullable)
        })
        .collect();
    
    sql.push_str(&column_definitions.join(",\n"));
    sql.push_str("\n);");
    
    sql
}

fn escape_identifier(name: &str, dialect: SqlDialect) -> String {
    match dialect {
        SqlDialect::SQLite | SqlDialect::PostgreSQL => format!("\"{}\"", name.replace("\"", "\"\"")),
        SqlDialect::MySQL => format!("`{}`", name.replace("`", "``")),
        SqlDialect::SqlServer => format!("[{}]", name.replace("]", "]]")),
    }
}

fn map_to_sql_type(data_type: &str, sample_values: &[String], dialect: SqlDialect) -> String {
    match data_type {
        "Numeric" => map_numeric_type(sample_values, dialect),
        "Text" => map_text_type(sample_values, dialect),
        "Long Text" => map_long_text_type(dialect),
        _ => map_text_type(sample_values, dialect),
    }
}

fn map_numeric_type(sample_values: &[String], dialect: SqlDialect) -> String {
    let has_decimals = sample_values.iter().any(|v| v.contains('.'));
    
    if has_decimals {
        match dialect {
            SqlDialect::SQLite => " REAL".to_string(),
            SqlDialect::PostgreSQL => " NUMERIC".to_string(),
            SqlDialect::MySQL => " DECIMAL(10,2)".to_string(),
            SqlDialect::SqlServer => " DECIMAL(10,2)".to_string(),
        }
    } else {
        let max_value = sample_values
            .iter()
            .filter_map(|v| v.parse::<i64>().ok())
            .max()
            .unwrap_or(0);
        
        match dialect {
            SqlDialect::SQLite => " INTEGER".to_string(),
            SqlDialect::PostgreSQL => {
                if max_value > i32::MAX as i64 {
                    " BIGINT".to_string()
                } else {
                    " INTEGER".to_string()
                }
            }
            SqlDialect::MySQL => {
                if max_value > i32::MAX as i64 {
                    " BIGINT".to_string()
                } else {
                    " INT".to_string()
                }
            }
            SqlDialect::SqlServer => {
                if max_value > i32::MAX as i64 {
                    " BIGINT".to_string()
                } else {
                    " INT".to_string()
                }
            }
        }
    }
}

fn map_text_type(sample_values: &[String], dialect: SqlDialect) -> String {
    let max_length = sample_values.iter().map(|v| v.len()).max().unwrap_or(255);
    let suggested_length = std::cmp::min(max_length * 2, 255);
    
    match dialect {
        SqlDialect::SQLite => " TEXT".to_string(),
        SqlDialect::PostgreSQL => format!(" VARCHAR({})", suggested_length),
        SqlDialect::MySQL => format!(" VARCHAR({})", suggested_length),
        SqlDialect::SqlServer => format!(" NVARCHAR({})", suggested_length),
    }
}

fn map_long_text_type(dialect: SqlDialect) -> String {
    match dialect {
        SqlDialect::SQLite => " TEXT".to_string(),
        SqlDialect::PostgreSQL => " TEXT".to_string(),
        SqlDialect::MySQL => " TEXT".to_string(),
        SqlDialect::SqlServer => " NVARCHAR(MAX)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_column(name: &str, data_type: &str, null_count: usize, sample_values: Vec<String>) -> ColumnProfile {
        ColumnProfile {
            name: name.to_string(),
            data_type: data_type.to_string(),
            null_count,
            unique_count: sample_values.len(),
            sample_values,
            stats: String::new(),
        }
    }

    #[test]
    fn test_sql_dialect_next() {
        assert!(matches!(SqlDialect::SQLite.next(), SqlDialect::PostgreSQL));
        assert!(matches!(SqlDialect::PostgreSQL.next(), SqlDialect::MySQL));
        assert!(matches!(SqlDialect::MySQL.next(), SqlDialect::SqlServer));
        assert!(matches!(SqlDialect::SqlServer.next(), SqlDialect::SQLite));
    }

    #[test]
    fn test_sql_dialect_name() {
        assert_eq!(SqlDialect::SQLite.name(), "SQLite");
        assert_eq!(SqlDialect::PostgreSQL.name(), "PostgreSQL");
        assert_eq!(SqlDialect::MySQL.name(), "MySQL");
        assert_eq!(SqlDialect::SqlServer.name(), "SQL Server");
    }

    #[test]
    fn test_escape_identifier_sqlite() {
        assert_eq!(escape_identifier("simple", SqlDialect::SQLite), "\"simple\"");
        assert_eq!(escape_identifier("with\"quote", SqlDialect::SQLite), "\"with\"\"quote\"");
        assert_eq!(escape_identifier("with space", SqlDialect::SQLite), "\"with space\"");
    }

    #[test]
    fn test_escape_identifier_postgresql() {
        assert_eq!(escape_identifier("simple", SqlDialect::PostgreSQL), "\"simple\"");
        assert_eq!(escape_identifier("with\"quote", SqlDialect::PostgreSQL), "\"with\"\"quote\"");
    }

    #[test]
    fn test_escape_identifier_mysql() {
        assert_eq!(escape_identifier("simple", SqlDialect::MySQL), "`simple`");
        assert_eq!(escape_identifier("with`backtick", SqlDialect::MySQL), "`with``backtick`");
    }

    #[test]
    fn test_escape_identifier_sqlserver() {
        assert_eq!(escape_identifier("simple", SqlDialect::SqlServer), "[simple]");
        assert_eq!(escape_identifier("with]bracket", SqlDialect::SqlServer), "[with]]bracket]");
    }

    #[test]
    fn test_map_numeric_type_integer_sqlite() {
        let samples = vec!["1".to_string(), "2".to_string(), "100".to_string()];
        assert_eq!(map_numeric_type(&samples, SqlDialect::SQLite), " INTEGER");
    }

    #[test]
    fn test_map_numeric_type_decimal_sqlite() {
        let samples = vec!["1.5".to_string(), "2.7".to_string(), "100.99".to_string()];
        assert_eq!(map_numeric_type(&samples, SqlDialect::SQLite), " REAL");
    }

    #[test]
    fn test_map_numeric_type_integer_postgresql() {
        let samples = vec!["1".to_string(), "2".to_string(), "100".to_string()];
        assert_eq!(map_numeric_type(&samples, SqlDialect::PostgreSQL), " INTEGER");
    }

    #[test]
    fn test_map_numeric_type_bigint_postgresql() {
        let samples = vec!["9999999999".to_string()]; // > i32::MAX
        assert_eq!(map_numeric_type(&samples, SqlDialect::PostgreSQL), " BIGINT");
    }

    #[test]
    fn test_map_numeric_type_decimal_postgresql() {
        let samples = vec!["1.5".to_string(), "2.7".to_string()];
        assert_eq!(map_numeric_type(&samples, SqlDialect::PostgreSQL), " NUMERIC");
    }

    #[test]
    fn test_map_numeric_type_mysql() {
        let samples = vec!["1".to_string(), "2".to_string()];
        assert_eq!(map_numeric_type(&samples, SqlDialect::MySQL), " INT");

        let decimal_samples = vec!["1.5".to_string()];
        assert_eq!(map_numeric_type(&decimal_samples, SqlDialect::MySQL), " DECIMAL(10,2)");
    }

    #[test]
    fn test_map_text_type_all_dialects() {
        let samples = vec!["hello".to_string(), "world".to_string()];

        assert_eq!(map_text_type(&samples, SqlDialect::SQLite), " TEXT");
        assert_eq!(map_text_type(&samples, SqlDialect::PostgreSQL), " VARCHAR(10)");
        assert_eq!(map_text_type(&samples, SqlDialect::MySQL), " VARCHAR(10)");
        assert_eq!(map_text_type(&samples, SqlDialect::SqlServer), " NVARCHAR(10)");
    }

    #[test]
    fn test_map_text_type_max_length_cap() {
        // Create a very long string
        let long_string = "a".repeat(200);
        let samples = vec![long_string];

        // Should cap at 255
        assert_eq!(map_text_type(&samples, SqlDialect::PostgreSQL), " VARCHAR(255)");
    }

    #[test]
    fn test_map_long_text_type() {
        assert_eq!(map_long_text_type(SqlDialect::SQLite), " TEXT");
        assert_eq!(map_long_text_type(SqlDialect::PostgreSQL), " TEXT");
        assert_eq!(map_long_text_type(SqlDialect::MySQL), " TEXT");
        assert_eq!(map_long_text_type(SqlDialect::SqlServer), " NVARCHAR(MAX)");
    }

    #[test]
    fn test_generate_create_table_simple() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, vec!["1".to_string(), "2".to_string()]),
            create_test_column("name", "Text", 0, vec!["Alice".to_string(), "Bob".to_string()]),
        ];

        let sql = generate_create_table("users", &columns, SqlDialect::SQLite);

        assert!(sql.contains("CREATE TABLE \"users\""));
        assert!(sql.contains("\"id\" INTEGER NOT NULL"));
        assert!(sql.contains("\"name\" TEXT NOT NULL"));
    }

    #[test]
    fn test_generate_create_table_with_nulls() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, vec!["1".to_string()]),
            create_test_column("email", "Text", 1, vec!["test@example.com".to_string()]),
        ];

        let sql = generate_create_table("users", &columns, SqlDialect::PostgreSQL);

        assert!(sql.contains("\"id\""));
        assert!(sql.contains("NOT NULL"));
        assert!(sql.contains("\"email\""));
        // email should not have NOT NULL since null_count > 0
        assert!(!sql.contains("\"email\" VARCHAR(30) NOT NULL"));
    }

    #[test]
    fn test_generate_create_table_mysql() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, vec!["1".to_string()]),
            create_test_column("name", "Text", 0, vec!["Alice".to_string()]),
        ];

        let sql = generate_create_table("products", &columns, SqlDialect::MySQL);

        assert!(sql.contains("CREATE TABLE `products`"));
        assert!(sql.contains("`id` INT NOT NULL"));
        assert!(sql.contains("`name` VARCHAR(10) NOT NULL"));
    }

    #[test]
    fn test_generate_create_table_sqlserver() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, vec!["1".to_string()]),
        ];

        let sql = generate_create_table("orders", &columns, SqlDialect::SqlServer);

        assert!(sql.contains("CREATE TABLE [orders]"));
        assert!(sql.contains("[id] INT NOT NULL"));
    }

    #[test]
    fn test_generate_create_table_mixed_types() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, vec!["1".to_string(), "2".to_string()]),
            create_test_column("price", "Numeric", 0, vec!["19.99".to_string(), "29.99".to_string()]),
            create_test_column("description", "Long Text", 1, vec!["A very long description".to_string()]),
        ];

        let sql = generate_create_table("items", &columns, SqlDialect::PostgreSQL);

        assert!(sql.contains("\"id\" INTEGER NOT NULL"));
        assert!(sql.contains("\"price\" NUMERIC NOT NULL"));
        assert!(sql.contains("\"description\" TEXT"));
    }
}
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
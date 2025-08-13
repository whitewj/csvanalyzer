use crate::{ColumnProfile, sql_generator::SqlDialect};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

pub fn render_erd(
    f: &mut Frame,
    area: Rect,
    table_name: &str,
    columns: &[ColumnProfile],
    dialect: SqlDialect,
    scroll_offset: usize,
) {
    let table_block = Block::default()
        .borders(Borders::ALL)
        .title(format!("ERD - {} ({})", table_name, dialect.name()));

    let inner_area = table_block.inner(area);
    f.render_widget(table_block, area);

    // Calculate available height for content
    let content_height = inner_area.height as usize;
    
    // Generate ERD content
    let erd_lines = generate_table_diagram(table_name, columns, dialect);
    
    // Apply scrolling
    let visible_lines: Vec<Line> = erd_lines
        .iter()
        .skip(scroll_offset)
        .take(content_height)
        .cloned()
        .collect();

    let erd_widget = Paragraph::new(visible_lines)
        .wrap(Wrap { trim: false });
    f.render_widget(erd_widget, inner_area);
}

fn generate_table_diagram(
    table_name: &str,
    columns: &[ColumnProfile],
    dialect: SqlDialect,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    
    // Calculate the width needed for the table
    // Include space for the nullable indicator (*) in column name width
    let max_name_width = columns.iter()
        .map(|col| col.name.len() + 1) // +1 for potential * indicator
        .max()
        .unwrap_or(11)
        .max("Column".len())
        .max(table_name.len());
    
    let max_type_width = columns.iter()
        .map(|col| get_sql_type_display(&col.data_type, &col.sample_values, dialect).len())
        .max()
        .unwrap_or(10)
        .max("Type".len());
    
    // Width calculation: │ + space + name_col + space + │ + space + type_col + space + │
    let table_width = 1 + 1 + max_name_width + 1 + 1 + 1 + max_type_width + 1 + 1;
    let table_width = table_width.max(table_name.len() + 4);

    // Top border
    lines.push(Line::from(format!("┌{}┐", "─".repeat(table_width - 2))));
    
    // Table name header
    let padding = (table_width - table_name.len() - 2) / 2;
    let extra_padding = (table_width - table_name.len() - 2) % 2;
    lines.push(Line::from(vec![
        Span::raw("│".to_string()),
        Span::raw(" ".repeat(padding)),
        Span::styled(
            table_name.to_string(),
            Style::default()
                .add_modifier(Modifier::BOLD)
                .fg(Color::Cyan),
        ),
        Span::raw(" ".repeat(padding + extra_padding)),
        Span::raw("│".to_string()),
    ]));
    
    // Separator line
    lines.push(Line::from(format!("├{}┤", "─".repeat(table_width - 2))));
    
    // Column headers
    lines.push(Line::from(vec![
        Span::raw("│ ".to_string()),
        Span::styled(
            format!("{:<width$}", "Column", width = max_name_width),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │ ".to_string()),
        Span::styled(
            format!("{:<width$}", "Type", width = max_type_width),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │".to_string()),
    ]));
    
    lines.push(Line::from(format!("├{}┤", "─".repeat(table_width - 2))));
    
    // Column rows
    for column in columns {
        let sql_type = get_sql_type_display(&column.data_type, &column.sample_values, dialect);
        let nullable_indicator = if column.null_count > 0 { "" } else { "*" };
        
        // Format column name with indicator, left-aligned
        let column_display = format!("{}{}", &column.name, nullable_indicator);
        
        lines.push(Line::from(vec![
            Span::raw("│ ".to_string()),
            // Column name with key indicator, left-aligned
            Span::styled(
                format!("{:<width$}", column_display, width = max_name_width),
                if nullable_indicator == "*" {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                },
            ),
            Span::raw(" │ ".to_string()),
            Span::styled(
                format!("{:<width$}", sql_type, width = max_type_width),
                Style::default().fg(Color::Green),
            ),
            Span::raw(" │".to_string()),
        ]));
    }
    
    // Bottom border
    lines.push(Line::from(format!("└{}┘", "─".repeat(table_width - 2))));
    
    // Legend
    lines.push(Line::from("".to_string()));
    lines.push(Line::from(vec![
        Span::styled("Legend: ".to_string(), Style::default().add_modifier(Modifier::BOLD)),
        Span::styled("* ".to_string(), Style::default().fg(Color::Yellow)),
        Span::raw("= NOT NULL".to_string()),
    ]));
    
    lines
}

fn get_sql_type_display(data_type: &str, sample_values: &[String], dialect: SqlDialect) -> String {
    match data_type {
        "Numeric" => {
            let has_decimals = sample_values.iter().any(|v| v.contains('.'));
            if has_decimals {
                match dialect {
                    SqlDialect::SQLite => "REAL".to_string(),
                    SqlDialect::PostgreSQL => "NUMERIC".to_string(),
                    SqlDialect::MySQL => "DECIMAL(10,2)".to_string(),
                    SqlDialect::SqlServer => "DECIMAL(10,2)".to_string(),
                }
            } else {
                match dialect {
                    SqlDialect::SQLite => "INTEGER".to_string(),
                    SqlDialect::PostgreSQL => "INTEGER".to_string(),
                    SqlDialect::MySQL => "INT".to_string(),
                    SqlDialect::SqlServer => "INT".to_string(),
                }
            }
        }
        "Text" => {
            let max_length = sample_values.iter().map(|v| v.len()).max().unwrap_or(255);
            let suggested_length = std::cmp::min(max_length * 2, 255);
            
            match dialect {
                SqlDialect::SQLite => "TEXT".to_string(),
                SqlDialect::PostgreSQL => format!("VARCHAR({})", suggested_length),
                SqlDialect::MySQL => format!("VARCHAR({})", suggested_length),
                SqlDialect::SqlServer => format!("NVARCHAR({})", suggested_length),
            }
        }
        "Long Text" => {
            match dialect {
                SqlDialect::SQLite => "TEXT".to_string(),
                SqlDialect::PostgreSQL => "TEXT".to_string(),
                SqlDialect::MySQL => "TEXT".to_string(),
                SqlDialect::SqlServer => "NVARCHAR(MAX)".to_string(),
            }
        }
        _ => "TEXT".to_string(),
    }
}
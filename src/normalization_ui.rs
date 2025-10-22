use csv_profiler::normalization_analyzer::{NormalizationRecommendation, NormalizedTable};
use csv_profiler::sql_generator::{SqlDialect, generate_create_table};
use csv_profiler::erd_renderer::render_erd;
use super::NormalizationSubMode;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn render_normalization(
    f: &mut Frame,
    area: Rect,
    recommendation: &NormalizationRecommendation,
    sub_mode: NormalizationSubMode,
    current_table_index: usize,
    sql_dialect: SqlDialect,
    scroll_offset: usize,
) {
    match sub_mode {
        NormalizationSubMode::Overview => render_overview(f, area, recommendation, scroll_offset),
        NormalizationSubMode::TableList => render_table_list(f, area, recommendation, current_table_index),
        NormalizationSubMode::TableSql => {
            if let Some(table) = recommendation.tables.get(current_table_index) {
                render_table_sql(f, area, table, sql_dialect, scroll_offset);
            }
        }
        NormalizationSubMode::TableErd => {
            if let Some(table) = recommendation.tables.get(current_table_index) {
                render_erd(f, area, &table.name, &table.columns, sql_dialect, scroll_offset);
            }
        }
    }
}

fn render_overview(
    f: &mut Frame,
    area: Rect,
    recommendation: &NormalizationRecommendation,
    scroll_offset: usize,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title("Normalization Overview");
    
    let inner_area = block.inner(area);
    f.render_widget(block, area);
    
    let content_height = inner_area.height as usize;
    
    // Generate overview content
    let mut lines = Vec::new();
    
    // Add explanation
    let explanation_lines: Vec<&str> = recommendation.explanation.lines().collect();
    for line in explanation_lines {
        lines.push(Line::from(line.to_string()));
    }
    
    // Apply scrolling
    let visible_lines: Vec<Line> = lines
        .iter()
        .skip(scroll_offset)
        .take(content_height)
        .cloned()
        .collect();
    
    let overview_widget = Paragraph::new(visible_lines)
        .wrap(Wrap { trim: false });
    f.render_widget(overview_widget, inner_area);
}

fn render_table_list(
    f: &mut Frame,
    area: Rect,
    recommendation: &NormalizationRecommendation,
    current_table_index: usize,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title("Normalized Tables");
    
    let inner_area = block.inner(area);
    f.render_widget(block, area);
    
    let items: Vec<ListItem> = recommendation.tables
        .iter()
        .enumerate()
        .map(|(i, table)| {
            let content = format!(
                "{} - {} columns{}{}",
                table.name,
                table.columns.len(),
                if table.primary_key.is_some() { " (has PK)" } else { "" },
                if !table.foreign_keys.is_empty() { 
                    format!(" ({} FK)", table.foreign_keys.len()) 
                } else { 
                    String::new() 
                }
            );
            
            if i == current_table_index {
                ListItem::new(content).style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
            } else {
                ListItem::new(content)
            }
        })
        .collect();
    
    let list = List::new(items)
        .highlight_style(Style::default().fg(Color::Yellow));
    
    f.render_widget(list, inner_area);
}

fn render_table_sql(
    f: &mut Frame,
    area: Rect,
    table: &NormalizedTable,
    dialect: SqlDialect,
    scroll_offset: usize,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(format!("SQL for {} - {}", table.name, dialect.name()));
    
    let inner_area = block.inner(area);
    f.render_widget(block, area);
    
    // Generate SQL with foreign key constraints
    let mut sql = generate_create_table(&table.name, &table.columns, dialect);
    
    // Add foreign key constraints
    if !table.foreign_keys.is_empty() {
        sql.pop(); // Remove );
        sql.pop(); 
        sql.push_str(",\n");
        
        for fk in &table.foreign_keys {
            sql.push_str(&format!(
                "    CONSTRAINT fk_{} FOREIGN KEY ({}) REFERENCES {} ({})",
                fk.column,
                escape_identifier(&fk.column, dialect),
                escape_identifier(&fk.references_table, dialect),
                escape_identifier(&fk.references_column, dialect)
            ));
            if fk != table.foreign_keys.last().unwrap() {
                sql.push_str(",\n");
            }
        }
        sql.push_str("\n);");
    }
    
    let all_lines: Vec<&str> = sql.lines().collect();
    let content_height = inner_area.height as usize;
    
    let visible_lines: Vec<Line> = all_lines
        .iter()
        .skip(scroll_offset)
        .take(content_height)
        .map(|line| Line::from(*line))
        .collect();
    
    let sql_widget = Paragraph::new(visible_lines)
        .wrap(Wrap { trim: false });
    f.render_widget(sql_widget, inner_area);
}

fn escape_identifier(name: &str, dialect: SqlDialect) -> String {
    match dialect {
        SqlDialect::SQLite | SqlDialect::PostgreSQL => format!("\"{}\"", name.replace("\"", "\"\"")),
        SqlDialect::MySQL => format!("`{}`", name.replace("`", "``")),
        SqlDialect::SqlServer => format!("[{}]", name.replace("]", "]]")),
    }
}
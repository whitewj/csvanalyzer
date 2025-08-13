use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame, Terminal,
};
use std::{
    collections::HashMap,
    io::{self, BufReader},
    path::PathBuf,
};

mod sql_generator;
mod erd_renderer;
mod normalization_analyzer;
mod normalization_ui;
use sql_generator::{SqlDialect, generate_create_table};
use erd_renderer::render_erd;
use normalization_analyzer::{analyze_normalization, NormalizationRecommendation};
use normalization_ui::render_normalization;

#[derive(Debug, Clone, Copy)]
enum ViewMode {
    Profile,
    Sql,
    Erd,
    Normalization,
}

#[derive(Debug, Clone, Copy)]
enum NormalizationSubMode {
    Overview,
    TableList,
    TableSql,
    TableErd,
}

#[derive(Parser)]
#[command(name = "csv-profiler")]
#[command(about = "A TUI application for profiling CSV data")]
struct Args {
    #[arg(help = "Path to the CSV file")]
    file: PathBuf,
}

#[derive(Debug, Clone)]
struct ColumnProfile {
    name: String,
    data_type: String,
    null_count: usize,
    unique_count: usize,
    sample_values: Vec<String>,
    stats: String,
}

struct App {
    columns: Vec<ColumnProfile>,
    current_column: usize,
    should_quit: bool,
    view_mode: ViewMode,
    sql_dialect: SqlDialect,
    table_name: String,
    sql_scroll_offset: usize,
    erd_scroll_offset: usize,
    normalization_recommendation: Option<NormalizationRecommendation>,
    normalization_sub_mode: NormalizationSubMode,
    current_normalized_table: usize,
    normalization_scroll_offset: usize,
}

impl App {
    fn new(csv_path: &PathBuf) -> Result<Self> {
        let columns = profile_csv(csv_path)?;
        let table_name = csv_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("csv_table")
            .to_string();
        
        // Analyze normalization opportunities
        let normalization_recommendation = Some(analyze_normalization(&columns, &table_name));
        
        Ok(Self {
            columns,
            current_column: 0,
            should_quit: false,
            view_mode: ViewMode::Profile,
            sql_dialect: SqlDialect::SQLite,
            table_name,
            sql_scroll_offset: 0,
            erd_scroll_offset: 0,
            normalization_recommendation,
            normalization_sub_mode: NormalizationSubMode::Overview,
            current_normalized_table: 0,
            normalization_scroll_offset: 0,
        })
    }

    fn next_column(&mut self) {
        if self.current_column < self.columns.len().saturating_sub(1) {
            self.current_column += 1;
        }
    }

    fn previous_column(&mut self) {
        if self.current_column > 0 {
            self.current_column -= 1;
        }
    }

    fn quit(&mut self) {
        self.should_quit = true;
    }

    fn toggle_view_mode(&mut self) {
        self.view_mode = match self.view_mode {
            ViewMode::Profile => ViewMode::Sql,
            ViewMode::Sql => ViewMode::Erd,
            ViewMode::Erd => ViewMode::Normalization,
            ViewMode::Normalization => ViewMode::Profile,
        };
        match self.view_mode {
            ViewMode::Sql => self.reset_sql_scroll(),
            ViewMode::Erd => self.reset_erd_scroll(),
            ViewMode::Normalization => {
                self.normalization_sub_mode = NormalizationSubMode::Overview;
                self.reset_normalization_scroll();
            }
            _ => {}
        }
    }

    fn cycle_sql_dialect(&mut self) {
        self.sql_dialect = self.sql_dialect.next();
        self.sql_scroll_offset = 0; // Reset scroll when changing dialect
    }

    fn scroll_sql_up(&mut self) {
        if self.sql_scroll_offset > 0 {
            self.sql_scroll_offset -= 1;
        }
    }

    fn scroll_sql_down(&mut self, max_lines: usize) {
        let sql = generate_create_table(&self.table_name, &self.columns, self.sql_dialect);
        let total_lines = sql.lines().count();
        if self.sql_scroll_offset + max_lines < total_lines {
            self.sql_scroll_offset += 1;
        }
    }

    fn reset_sql_scroll(&mut self) {
        self.sql_scroll_offset = 0;
    }

    fn scroll_erd_up(&mut self) {
        if self.erd_scroll_offset > 0 {
            self.erd_scroll_offset -= 1;
        }
    }

    fn scroll_erd_down(&mut self, max_lines: usize) {
        // Calculate total ERD lines needed (header + columns + padding)
        let total_lines = self.columns.len() + 4; // Table header + border lines
        if self.erd_scroll_offset + max_lines < total_lines {
            self.erd_scroll_offset += 1;
        }
    }

    fn reset_erd_scroll(&mut self) {
        self.erd_scroll_offset = 0;
    }

    fn scroll_normalization_up(&mut self) {
        if self.normalization_scroll_offset > 0 {
            self.normalization_scroll_offset -= 1;
        }
    }

    fn scroll_normalization_down(&mut self, _max_lines: usize) {
        // This will need to be adjusted based on content
        self.normalization_scroll_offset += 1;
    }

    fn reset_normalization_scroll(&mut self) {
        self.normalization_scroll_offset = 0;
    }

    fn next_normalized_table(&mut self) {
        if let Some(recommendation) = &self.normalization_recommendation {
            if self.current_normalized_table < recommendation.tables.len().saturating_sub(1) {
                self.current_normalized_table += 1;
                self.reset_normalization_scroll();
            }
        }
    }

    fn previous_normalized_table(&mut self) {
        if self.current_normalized_table > 0 {
            self.current_normalized_table -= 1;
            self.reset_normalization_scroll();
        }
    }

    fn toggle_normalization_sub_mode(&mut self) {
        self.normalization_sub_mode = match self.normalization_sub_mode {
            NormalizationSubMode::Overview => NormalizationSubMode::TableList,
            NormalizationSubMode::TableList => NormalizationSubMode::TableSql,
            NormalizationSubMode::TableSql => NormalizationSubMode::TableErd,
            NormalizationSubMode::TableErd => NormalizationSubMode::Overview,
        };
        self.reset_normalization_scroll();
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(&args.file)?;
    let res = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("Error: {:?}", err);
    }

    Ok(())
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> Result<()> {
    loop {
        let terminal_size = terminal.size()?;
        terminal.draw(|f| ui(f, app))?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') => app.quit(),
                KeyCode::Char('s') => app.toggle_view_mode(),
                KeyCode::Char('d') => {
                    if matches!(app.view_mode, ViewMode::Sql | ViewMode::Erd | ViewMode::Normalization) {
                        app.cycle_sql_dialect();
                    }
                },
                KeyCode::Tab => {
                    if matches!(app.view_mode, ViewMode::Normalization) {
                        app.toggle_normalization_sub_mode();
                    }
                },
                KeyCode::Up | KeyCode::Char('k') => {
                    match app.view_mode {
                        ViewMode::Sql => app.scroll_sql_up(),
                        ViewMode::Erd => app.scroll_erd_up(),
                        ViewMode::Normalization => app.scroll_normalization_up(),
                        _ => {}
                    }
                },
                KeyCode::Down | KeyCode::Char('j') => {
                    match app.view_mode {
                        ViewMode::Sql => {
                            let content_height = terminal_size.height.saturating_sub(8) as usize;
                            app.scroll_sql_down(content_height);
                        },
                        ViewMode::Erd => {
                            let content_height = terminal_size.height.saturating_sub(8) as usize;
                            app.scroll_erd_down(content_height);
                        },
                        ViewMode::Normalization => {
                            let content_height = terminal_size.height.saturating_sub(8) as usize;
                            app.scroll_normalization_down(content_height);
                        },
                        _ => {}
                    }
                },
                KeyCode::PageUp => {
                    match app.view_mode {
                        ViewMode::Sql => {
                            for _ in 0..10 {
                                app.scroll_sql_up();
                            }
                        },
                        ViewMode::Erd => {
                            for _ in 0..10 {
                                app.scroll_erd_up();
                            }
                        },
                        _ => {}
                    }
                },
                KeyCode::PageDown => {
                    match app.view_mode {
                        ViewMode::Sql => {
                            let content_height = terminal_size.height.saturating_sub(8) as usize;
                            for _ in 0..10 {
                                app.scroll_sql_down(content_height);
                            }
                        },
                        ViewMode::Erd => {
                            let content_height = terminal_size.height.saturating_sub(8) as usize;
                            for _ in 0..10 {
                                app.scroll_erd_down(content_height);
                            }
                        },
                        _ => {}
                    }
                },
                KeyCode::Home => {
                    match app.view_mode {
                        ViewMode::Sql => app.reset_sql_scroll(),
                        ViewMode::Erd => app.reset_erd_scroll(),
                        _ => {}
                    }
                },
                KeyCode::Right | KeyCode::Char('l') => {
                    match app.view_mode {
                        ViewMode::Profile => app.next_column(),
                        ViewMode::Normalization => app.next_normalized_table(),
                        _ => {}
                    }
                },
                KeyCode::Left | KeyCode::Char('h') => {
                    match app.view_mode {
                        ViewMode::Profile => app.previous_column(),
                        ViewMode::Normalization => app.previous_normalized_table(),
                        _ => {}
                    }
                },
                _ => {}
            }
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn ui(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    let mode_text = match app.view_mode {
        ViewMode::Profile => format!(
            "Profile Mode - Column {} of {} - Use ←/→ or h/l to navigate, s for next mode, q to quit",
            app.current_column + 1,
            app.columns.len()
        ),
        ViewMode::Sql => format!(
            "SQL Mode ({}) - Use d to change dialect, s for next mode, q to quit",
            app.sql_dialect.name()
        ),
        ViewMode::Erd => format!(
            "ERD Mode ({}) - Use d to change dialect, s for next mode, q to quit",
            app.sql_dialect.name()
        ),
        ViewMode::Normalization => {
            let sub_mode_text = match app.normalization_sub_mode {
                NormalizationSubMode::Overview => "Overview",
                NormalizationSubMode::TableList => "Table List",
                NormalizationSubMode::TableSql => "Table SQL",
                NormalizationSubMode::TableErd => "Table ERD",
            };
            if let Some(rec) = &app.normalization_recommendation {
                format!(
                    "Normalization Mode ({}) - Table {}/{} - Use Tab for sub-mode, ←/→ for tables, s for next mode",
                    sub_mode_text,
                    app.current_normalized_table + 1,
                    rec.tables.len()
                )
            } else {
                format!("Normalization Mode ({}) - No recommendations", sub_mode_text)
            }
        },
    };
    
    let title = Paragraph::new(mode_text)
        .block(Block::default().borders(Borders::ALL).title("Navigation"));
    f.render_widget(title, chunks[0]);

    match app.view_mode {
        ViewMode::Profile => {
            if let Some(column) = app.columns.get(app.current_column) {
                let content_chunks = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
                    .split(chunks[1]);

                let info_text = vec![
                    Line::from(vec![
                        Span::styled("Column: ", Style::default().add_modifier(Modifier::BOLD)),
                        Span::raw(&column.name),
                    ]),
                    Line::from(vec![
                        Span::styled("Type: ", Style::default().add_modifier(Modifier::BOLD)),
                        Span::raw(&column.data_type),
                    ]),
                    Line::from(vec![
                        Span::styled("Null Count: ", Style::default().add_modifier(Modifier::BOLD)),
                        Span::raw(column.null_count.to_string()),
                    ]),
                    Line::from(vec![
                        Span::styled("Unique Values: ", Style::default().add_modifier(Modifier::BOLD)),
                        Span::raw(column.unique_count.to_string()),
                    ]),
                    Line::from(""),
                    Line::from(vec![
                        Span::styled("Statistics:", Style::default().add_modifier(Modifier::BOLD)),
                    ]),
                    Line::from(column.stats.clone()),
                ];

                let info = Paragraph::new(info_text)
                    .block(Block::default().borders(Borders::ALL).title("Column Info"))
                    .wrap(Wrap { trim: true });
                f.render_widget(info, content_chunks[0]);

                let sample_items: Vec<ListItem> = column
                    .sample_values
                    .iter()
                    .enumerate()
                    .map(|(i, value)| {
                        ListItem::new(format!("{}. {}", i + 1, value))
                    })
                    .collect();

                let samples = List::new(sample_items)
                    .block(Block::default().borders(Borders::ALL).title("Sample Values"));
                f.render_widget(samples, content_chunks[1]);
            }
        }
        ViewMode::Sql => {
            let sql = generate_create_table(&app.table_name, &app.columns, app.sql_dialect);
            let all_lines: Vec<&str> = sql.lines().collect();
            
            // Calculate available height for content (subtracting borders)
            let content_height = chunks[1].height.saturating_sub(2) as usize;
            
            // Get the visible slice of lines based on scroll offset
            let visible_lines: Vec<Line> = all_lines
                .iter()
                .skip(app.sql_scroll_offset)
                .take(content_height)
                .map(|line| Line::from(*line))
                .collect();
            
            // Show scroll indicator in title
            let scroll_indicator = if all_lines.len() > content_height {
                format!(" (Scroll: {}/{})", 
                    app.sql_scroll_offset + 1, 
                    all_lines.len().saturating_sub(content_height) + 1)
            } else {
                String::new()
            };
            
            let sql_widget = Paragraph::new(visible_lines)
                .block(Block::default().borders(Borders::ALL)
                    .title(format!("CREATE TABLE - {}{}", app.sql_dialect.name(), scroll_indicator)))
                .wrap(Wrap { trim: false });
            f.render_widget(sql_widget, chunks[1]);
        }
        ViewMode::Erd => {
            render_erd(f, chunks[1], &app.table_name, &app.columns, app.sql_dialect, app.erd_scroll_offset);
        }
        ViewMode::Normalization => {
            if let Some(recommendation) = &app.normalization_recommendation {
                render_normalization(
                    f,
                    chunks[1],
                    recommendation,
                    app.normalization_sub_mode,
                    app.current_normalized_table,
                    app.sql_dialect,
                    app.normalization_scroll_offset,
                );
            } else {
                let no_rec = Paragraph::new("No normalization recommendations available")
                    .block(Block::default().borders(Borders::ALL).title("Normalization"));
                f.render_widget(no_rec, chunks[1]);
            }
        }
    }

    let help_text = match app.view_mode {
        ViewMode::Profile => "Press 'q' to quit, '←/→' or 'h/l' to navigate columns, 's' for next mode",
        ViewMode::Sql => "Press 'q' to quit, 's' for next mode, 'd' to cycle dialect, ↑/↓ or j/k to scroll, PgUp/PgDn, Home",
        ViewMode::Erd => "Press 'q' to quit, 's' for next mode, 'd' to cycle dialect, ↑/↓ or j/k to scroll",
        ViewMode::Normalization => "Press 'q' to quit, 's' for next mode, Tab for sub-mode, ←/→ for tables, ↑/↓ to scroll",
    };
    
    let help = Paragraph::new(help_text)
        .block(Block::default().borders(Borders::ALL).title("Help"));
    f.render_widget(help, chunks[2]);
}

fn profile_csv(path: &PathBuf) -> Result<Vec<ColumnProfile>> {
    let file = std::fs::File::open(path)?;
    let mut reader = csv::Reader::from_reader(BufReader::new(file));
    
    let headers = reader.headers()?.clone();
    let mut columns: Vec<ColumnProfile> = headers
        .iter()
        .map(|h| ColumnProfile {
            name: h.to_string(),
            data_type: "Unknown".to_string(),
            null_count: 0,
            unique_count: 0,
            sample_values: Vec::new(),
            stats: "No statistics available".to_string(),
        })
        .collect();

    let mut value_sets: Vec<HashMap<String, usize>> = vec![HashMap::new(); columns.len()];
    let mut row_count = 0;

    for result in reader.records() {
        let record = result?;
        row_count += 1;

        for (i, field) in record.iter().enumerate() {
            if let Some(column) = columns.get_mut(i) {
                if field.is_empty() {
                    column.null_count += 1;
                } else {
                    *value_sets[i].entry(field.to_string()).or_insert(0) += 1;
                    
                    if column.sample_values.len() < 10 && !column.sample_values.contains(&field.to_string()) {
                        column.sample_values.push(field.to_string());
                    }
                }
            }
        }
    }

    for (i, column) in columns.iter_mut().enumerate() {
        column.unique_count = value_sets[i].len();
        
        column.data_type = if value_sets[i].iter().all(|(k, _)| k.parse::<f64>().is_ok()) {
            "Numeric".to_string()
        } else if value_sets[i].iter().all(|(k, _)| k.len() < 50) {
            "Text".to_string()
        } else {
            "Long Text".to_string()
        };

        let fill_rate = ((row_count - column.null_count) as f64 / row_count as f64 * 100.0).round();
        let uniqueness = (column.unique_count as f64 / row_count as f64 * 100.0).round();
        
        column.stats = format!(
            "Fill Rate: {:.0}%\nUniqueness: {:.0}%\nTotal Rows: {}",
            fill_rate, uniqueness, row_count
        );
    }

    Ok(columns)
}

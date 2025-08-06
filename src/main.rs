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
use sql_generator::{SqlDialect, generate_create_table};

#[derive(Debug, Clone, Copy)]
enum ViewMode {
    Profile,
    Sql,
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
}

impl App {
    fn new(csv_path: &PathBuf) -> Result<Self> {
        let columns = profile_csv(csv_path)?;
        let table_name = csv_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("csv_table")
            .to_string();
        
        Ok(Self {
            columns,
            current_column: 0,
            should_quit: false,
            view_mode: ViewMode::Profile,
            sql_dialect: SqlDialect::SQLite,
            table_name,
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
            ViewMode::Sql => ViewMode::Profile,
        };
    }

    fn cycle_sql_dialect(&mut self) {
        self.sql_dialect = self.sql_dialect.next();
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
        terminal.draw(|f| ui(f, app))?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') => app.quit(),
                KeyCode::Char('s') => app.toggle_view_mode(),
                KeyCode::Char('d') => {
                    if matches!(app.view_mode, ViewMode::Sql) {
                        app.cycle_sql_dialect();
                    }
                },
                KeyCode::Right | KeyCode::Char('l') => {
                    if matches!(app.view_mode, ViewMode::Profile) {
                        app.next_column();
                    }
                },
                KeyCode::Left | KeyCode::Char('h') => {
                    if matches!(app.view_mode, ViewMode::Profile) {
                        app.previous_column();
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
            "Profile Mode - Column {} of {} - Use ←/→ or h/l to navigate, s for SQL mode, q to quit",
            app.current_column + 1,
            app.columns.len()
        ),
        ViewMode::Sql => format!(
            "SQL Mode ({}) - Use d to change dialect, s to return to profile, q to quit",
            app.sql_dialect.name()
        ),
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
            let sql_lines: Vec<Line> = sql.lines().map(|line| Line::from(line)).collect();
            
            let sql_widget = Paragraph::new(sql_lines)
                .block(Block::default().borders(Borders::ALL).title(format!("CREATE TABLE - {}", app.sql_dialect.name())))
                .wrap(Wrap { trim: false });
            f.render_widget(sql_widget, chunks[1]);
        }
    }

    let help_text = match app.view_mode {
        ViewMode::Profile => "Press 'q' to quit, '←/→' or 'h/l' to navigate columns, 's' for SQL mode",
        ViewMode::Sql => "Press 'q' to quit, 's' to return to profile mode, 'd' to cycle SQL dialect",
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

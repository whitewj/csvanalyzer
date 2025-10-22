// Public modules
pub mod sql_generator;
pub mod normalization_analyzer;
pub mod erd_renderer;

// Re-export commonly used types
pub use sql_generator::SqlDialect;

/// Column profile information from CSV analysis
#[derive(Debug, Clone)]
pub struct ColumnProfile {
    pub name: String,
    pub data_type: String,
    pub null_count: usize,
    pub unique_count: usize,
    pub sample_values: Vec<String>,
    pub stats: String,
}

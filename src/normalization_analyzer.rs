use crate::ColumnProfile;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct NormalizedTable {
    pub name: String,
    pub columns: Vec<ColumnProfile>,
    pub primary_key: Option<String>,
    pub foreign_keys: Vec<ForeignKey>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForeignKey {
    pub column: String,
    pub references_table: String,
    pub references_column: String,
}

#[derive(Debug, Clone)]
pub struct TableRelationship {
    pub from_table: String,
    pub to_table: String,
    pub relationship_type: RelationshipType,
    pub via_column: String,
}

#[derive(Debug, Clone)]
pub enum RelationshipType {
    OneToMany,
    ManyToOne,
    ManyToMany,
}

#[derive(Debug, Clone)]
pub struct NormalizationRecommendation {
    pub tables: Vec<NormalizedTable>,
    pub relationships: Vec<TableRelationship>,
    pub explanation: String,
}

pub fn analyze_normalization(
    columns: &[ColumnProfile],
    table_name: &str,
) -> NormalizationRecommendation {
    let mut tables = Vec::new();
    let mut relationships = Vec::new();
    
    // Identify potential entity types
    let _entities = identify_entities(columns);
    
    // Main table (fact table)
    let mut main_columns = Vec::new();
    let mut dimension_tables: HashMap<String, Vec<ColumnProfile>> = HashMap::new();
    
    // Find potential primary key
    let primary_key = find_primary_key(columns);
    
    // Group columns by entity type
    for column in columns {
        if let Some(entity) = detect_entity_type(&column.name, &column.sample_values) {
            dimension_tables
                .entry(entity.clone())
                .or_insert_with(Vec::new)
                .push(column.clone());
        } else {
            main_columns.push(column.clone());
        }
    }
    
    // Create main table
    if let Some(pk) = &primary_key {
        let main_table = NormalizedTable {
            name: table_name.to_string(),
            columns: main_columns.clone(),
            primary_key: Some(pk.clone()),
            foreign_keys: Vec::new(),
        };
        tables.push(main_table);
    }
    
    // Create dimension tables
    for (entity_type, entity_columns) in dimension_tables {
        // Check if this should be a separate table
        if should_normalize(&entity_columns, columns.len()) {
            let dim_table_name = format!("{}s", entity_type.to_lowercase());
            let dim_primary_key = format!("{}_id", entity_type.to_lowercase());
            
            // Get unique count before moving entity_columns
            let unique_count = entity_columns.first().map(|c| c.unique_count).unwrap_or(0);
            
            // Create dimension table
            let mut dim_columns = vec![
                ColumnProfile {
                    name: dim_primary_key.clone(),
                    data_type: "Numeric".to_string(),
                    null_count: 0,
                    unique_count: unique_count,
                    sample_values: Vec::new(),
                    stats: "Primary Key".to_string(),
                }
            ];
            dim_columns.extend(entity_columns);
            
            let dim_table = NormalizedTable {
                name: dim_table_name.clone(),
                columns: dim_columns,
                primary_key: Some(dim_primary_key.clone()),
                foreign_keys: Vec::new(),
            };
            
            tables.push(dim_table);
            
            // Add foreign key to main table
            if let Some(main_table) = tables.first_mut() {
                main_table.foreign_keys.push(ForeignKey {
                    column: dim_primary_key.clone(),
                    references_table: dim_table_name.clone(),
                    references_column: dim_primary_key.clone(),
                });
                
                // Add the foreign key column to main table
                main_table.columns.push(ColumnProfile {
                    name: dim_primary_key.clone(),
                    data_type: "Numeric".to_string(),
                    null_count: 0,
                    unique_count,
                    sample_values: Vec::new(),
                    stats: format!("Foreign Key to {}", dim_table_name),
                });
            }
            
            // Create relationship
            relationships.push(TableRelationship {
                from_table: dim_table_name,
                to_table: table_name.to_string(),
                relationship_type: RelationshipType::OneToMany,
                via_column: dim_primary_key,
            });
        }
    }
    
    // Special case: detect audit/activity tables
    let date_columns: Vec<&ColumnProfile> = columns.iter()
        .filter(|col| is_date_column(&col.name, &col.sample_values))
        .collect();
    
    if date_columns.len() >= 2 {
        let mut activity_columns = vec![
            ColumnProfile {
                name: "activity_id".to_string(),
                data_type: "Numeric".to_string(),
                null_count: 0,
                unique_count: columns[0].unique_count * 2, // Estimate
                sample_values: Vec::new(),
                stats: "Primary Key".to_string(),
            }
        ];
        
        if let Some(pk) = &primary_key {
            activity_columns.push(ColumnProfile {
                name: pk.clone(),
                data_type: "Numeric".to_string(),
                null_count: 0,
                unique_count: columns.iter()
                    .find(|c| c.name == *pk)
                    .map(|c| c.unique_count)
                    .unwrap_or(0),
                sample_values: Vec::new(),
                stats: format!("Foreign Key to {}", table_name),
            });
        }
        
        activity_columns.extend(date_columns.iter().map(|&col| col.clone()));
        
        let activity_table = NormalizedTable {
            name: format!("{}_activity", table_name),
            columns: activity_columns,
            primary_key: Some("activity_id".to_string()),
            foreign_keys: vec![
                ForeignKey {
                    column: primary_key.clone().unwrap_or_default(),
                    references_table: table_name.to_string(),
                    references_column: primary_key.clone().unwrap_or_default(),
                }
            ],
        };
        
        tables.push(activity_table);
        
        // Remove date columns from main table
        if let Some(main_table) = tables.first_mut() {
            main_table.columns.retain(|col| !is_date_column(&col.name, &col.sample_values));
        }
    }
    
    let explanation = generate_explanation(&tables, &relationships);
    
    NormalizationRecommendation {
        tables,
        relationships,
        explanation,
    }
}

fn identify_entities(columns: &[ColumnProfile]) -> HashSet<String> {
    let mut entities = HashSet::new();
    
    for column in columns {
        if column.name.ends_with("_id") || column.name == "id" {
            continue;
        }
        
        // Check for common entity patterns
        let entity_patterns = vec![
            ("department", vec!["dept", "department"]),
            ("location", vec!["city", "state", "country", "address"]),
            ("user", vec!["user", "employee", "person"]),
            ("product", vec!["product", "item", "sku"]),
            ("customer", vec!["customer", "client"]),
        ];
        
        for (entity, patterns) in entity_patterns {
            for pattern in patterns {
                if column.name.to_lowercase().contains(pattern) {
                    entities.insert(entity.to_string());
                }
            }
        }
    }
    
    entities
}

fn detect_entity_type(column_name: &str, sample_values: &[String]) -> Option<String> {
    let name_lower = column_name.to_lowercase();
    
    // Department detection
    if name_lower.contains("department") || name_lower.contains("dept") {
        return Some("department".to_string());
    }
    
    // Location detection
    if name_lower.contains("city") || name_lower.contains("location") 
        || name_lower.contains("state") || name_lower.contains("country") {
        return Some("location".to_string());
    }
    
    // Check sample values for patterns
    if sample_values.len() > 0 {
        let unique_values: HashSet<_> = sample_values.iter().collect();
        
        // If there are few unique values relative to total, it might be a dimension
        if unique_values.len() < 10 && !name_lower.contains("id") {
            if name_lower.contains("type") || name_lower.contains("category") {
                return Some("category".to_string());
            }
            if name_lower.contains("status") {
                return Some("status".to_string());
            }
        }
    }
    
    None
}

fn find_primary_key(columns: &[ColumnProfile]) -> Option<String> {
    // Look for explicit ID columns
    for column in columns {
        let name_lower = column.name.to_lowercase();
        if (name_lower == "id" || name_lower.ends_with("_id")) 
            && column.data_type == "Numeric" 
            && column.null_count == 0 {
            // Check if it has high uniqueness
            let uniqueness_ratio = column.unique_count as f64 / columns[0].unique_count as f64;
            if uniqueness_ratio > 0.95 {
                return Some(column.name.clone());
            }
        }
    }
    
    // Look for highly unique numeric columns
    for column in columns {
        if column.data_type == "Numeric" 
            && column.null_count == 0 
            && column.unique_count == columns[0].unique_count {
            return Some(column.name.clone());
        }
    }
    
    None
}

fn should_normalize(entity_columns: &[ColumnProfile], total_rows: usize) -> bool {
    if entity_columns.is_empty() {
        return false;
    }
    
    // Check if values repeat (low cardinality)
    let avg_unique = entity_columns.iter()
        .map(|col| col.unique_count)
        .sum::<usize>() / entity_columns.len().max(1);
    
    // If average unique values is less than 20% of total rows, consider normalizing
    (avg_unique as f64) < (total_rows as f64 * 0.2)
}

fn is_date_column(name: &str, sample_values: &[String]) -> bool {
    let name_lower = name.to_lowercase();
    
    // Check name patterns
    if name_lower.contains("date") || name_lower.contains("time") 
        || name_lower.contains("created") || name_lower.contains("updated")
        || name_lower.contains("modified") || name_lower.contains("login") {
        return true;
    }
    
    // Check sample values for date patterns
    if !sample_values.is_empty() {
        let date_patterns = vec![
            r"\d{4}-\d{2}-\d{2}",  // YYYY-MM-DD
            r"\d{2}/\d{2}/\d{4}",  // MM/DD/YYYY
            r"\d{2}-\d{2}-\d{4}",  // DD-MM-YYYY
        ];
        
        for value in sample_values.iter().take(3) {
            for pattern in &date_patterns {
                if regex::Regex::new(pattern).unwrap().is_match(value) {
                    return true;
                }
            }
        }
    }
    
    false
}

fn generate_explanation(tables: &[NormalizedTable], relationships: &[TableRelationship]) -> String {
    let mut explanation = String::new();

    explanation.push_str(&format!(
        "Recommended normalization into {} tables:\n\n",
        tables.len()
    ));

    for table in tables {
        explanation.push_str(&format!(
            "• {} table: {} columns",
            table.name,
            table.columns.len()
        ));

        if let Some(pk) = &table.primary_key {
            explanation.push_str(&format!(" (PK: {})", pk));
        }

        if !table.foreign_keys.is_empty() {
            explanation.push_str(&format!(
                " with {} foreign key(s)",
                table.foreign_keys.len()
            ));
        }

        explanation.push('\n');
    }

    if !relationships.is_empty() {
        explanation.push_str("\nRelationships:\n");
        for rel in relationships {
            explanation.push_str(&format!(
                "• {} → {} ({})\n",
                rel.from_table,
                rel.to_table,
                match rel.relationship_type {
                    RelationshipType::OneToMany => "1:N",
                    RelationshipType::ManyToOne => "N:1",
                    RelationshipType::ManyToMany => "N:N",
                }
            ));
        }
    }

    explanation
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_column(name: &str, data_type: &str, null_count: usize, unique_count: usize, sample_values: Vec<String>) -> ColumnProfile {
        ColumnProfile {
            name: name.to_string(),
            data_type: data_type.to_string(),
            null_count,
            unique_count,
            sample_values,
            stats: String::new(),
        }
    }

    #[test]
    fn test_find_primary_key_explicit_id() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, 100, vec!["1".to_string(), "2".to_string()]),
            create_test_column("name", "Text", 0, 50, vec!["Alice".to_string()]),
        ];

        let pk = find_primary_key(&columns);
        assert_eq!(pk, Some("id".to_string()));
    }

    #[test]
    fn test_find_primary_key_user_id() {
        let columns = vec![
            create_test_column("user_id", "Numeric", 0, 100, vec!["1".to_string()]),
            create_test_column("name", "Text", 0, 50, vec!["Alice".to_string()]),
        ];

        let pk = find_primary_key(&columns);
        assert_eq!(pk, Some("user_id".to_string()));
    }

    #[test]
    fn test_find_primary_key_with_nulls_should_fail() {
        let columns = vec![
            create_test_column("id", "Numeric", 1, 100, vec!["1".to_string()]), // has nulls
            create_test_column("name", "Text", 0, 50, vec!["Alice".to_string()]),
        ];

        let pk = find_primary_key(&columns);
        assert_eq!(pk, None);
    }

    #[test]
    fn test_find_primary_key_non_numeric() {
        let columns = vec![
            create_test_column("id", "Text", 0, 100, vec!["A1".to_string()]),
            create_test_column("name", "Text", 0, 50, vec!["Alice".to_string()]),
        ];

        let pk = find_primary_key(&columns);
        assert_eq!(pk, None);
    }

    #[test]
    fn test_find_primary_key_low_uniqueness() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, 50, vec!["1".to_string()]), // only 50% unique
            create_test_column("name", "Text", 0, 100, vec!["Alice".to_string()]),
        ];

        let pk = find_primary_key(&columns);
        assert_eq!(pk, None);
    }

    #[test]
    fn test_detect_entity_type_department() {
        assert_eq!(detect_entity_type("department", &vec![]), Some("department".to_string()));
        assert_eq!(detect_entity_type("dept_name", &vec![]), Some("department".to_string()));
    }

    #[test]
    fn test_detect_entity_type_location() {
        assert_eq!(detect_entity_type("city", &vec![]), Some("location".to_string()));
        assert_eq!(detect_entity_type("state", &vec![]), Some("location".to_string()));
        assert_eq!(detect_entity_type("country", &vec![]), Some("location".to_string()));
    }

    #[test]
    fn test_detect_entity_type_category() {
        let samples = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        assert_eq!(detect_entity_type("type", &samples), Some("category".to_string()));
        assert_eq!(detect_entity_type("category", &samples), Some("category".to_string()));
    }

    #[test]
    fn test_detect_entity_type_status() {
        let samples = vec!["active".to_string(), "inactive".to_string()];
        assert_eq!(detect_entity_type("status", &samples), Some("status".to_string()));
    }

    #[test]
    fn test_detect_entity_type_none() {
        assert_eq!(detect_entity_type("random_field", &vec![]), None);
        assert_eq!(detect_entity_type("description", &vec![]), None);
    }

    #[test]
    fn test_should_normalize_low_cardinality() {
        let columns = vec![
            create_test_column("department", "Text", 0, 5, vec![]), // 5 unique out of 100 = 5%
        ];

        assert!(should_normalize(&columns, 100));
    }

    #[test]
    fn test_should_normalize_high_cardinality() {
        let columns = vec![
            create_test_column("email", "Text", 0, 95, vec![]), // 95 unique out of 100 = 95%
        ];

        assert!(!should_normalize(&columns, 100));
    }

    #[test]
    fn test_should_normalize_empty() {
        assert!(!should_normalize(&vec![], 100));
    }

    #[test]
    fn test_is_date_column_by_name() {
        assert!(is_date_column("created_date", &vec![]));
        assert!(is_date_column("updated_at", &vec![]));
        assert!(is_date_column("modified_time", &vec![]));
        assert!(is_date_column("last_login", &vec![]));
        assert!(is_date_column("birth_date", &vec![]));
    }

    #[test]
    fn test_is_date_column_by_value_iso() {
        let samples = vec!["2024-01-15".to_string(), "2024-02-20".to_string()];
        assert!(is_date_column("some_field", &samples));
    }

    #[test]
    fn test_is_date_column_by_value_us_format() {
        let samples = vec!["01/15/2024".to_string(), "02/20/2024".to_string()];
        assert!(is_date_column("some_field", &samples));
    }

    #[test]
    fn test_is_date_column_not_date() {
        assert!(!is_date_column("name", &vec!["Alice".to_string()]));
        assert!(!is_date_column("age", &vec!["30".to_string()]));
    }

    #[test]
    fn test_identify_entities() {
        let columns = vec![
            create_test_column("id", "Numeric", 0, 100, vec![]),
            create_test_column("department", "Text", 0, 5, vec![]),
            create_test_column("city", "Text", 0, 10, vec![]),
            create_test_column("product_name", "Text", 0, 50, vec![]),
        ];

        let entities = identify_entities(&columns);

        assert!(entities.contains("department"));
        assert!(entities.contains("location"));
        assert!(entities.contains("product"));
    }

    #[test]
    fn test_foreign_key_equality() {
        let fk1 = ForeignKey {
            column: "dept_id".to_string(),
            references_table: "departments".to_string(),
            references_column: "dept_id".to_string(),
        };

        let fk2 = ForeignKey {
            column: "dept_id".to_string(),
            references_table: "departments".to_string(),
            references_column: "dept_id".to_string(),
        };

        let fk3 = ForeignKey {
            column: "user_id".to_string(),
            references_table: "users".to_string(),
            references_column: "user_id".to_string(),
        };

        assert_eq!(fk1, fk2);
        assert_ne!(fk1, fk3);
    }

    #[test]
    fn test_generate_explanation_single_table() {
        let tables = vec![
            NormalizedTable {
                name: "users".to_string(),
                columns: vec![],
                primary_key: Some("id".to_string()),
                foreign_keys: vec![],
            }
        ];

        let explanation = generate_explanation(&tables, &vec![]);

        assert!(explanation.contains("1 tables"));
        assert!(explanation.contains("users table"));
        assert!(explanation.contains("PK: id"));
    }

    #[test]
    fn test_generate_explanation_with_foreign_keys() {
        let tables = vec![
            NormalizedTable {
                name: "orders".to_string(),
                columns: vec![],
                primary_key: Some("order_id".to_string()),
                foreign_keys: vec![
                    ForeignKey {
                        column: "user_id".to_string(),
                        references_table: "users".to_string(),
                        references_column: "id".to_string(),
                    }
                ],
            }
        ];

        let explanation = generate_explanation(&tables, &vec![]);

        assert!(explanation.contains("orders table"));
        assert!(explanation.contains("1 foreign key"));
    }

    #[test]
    fn test_generate_explanation_with_relationships() {
        let tables = vec![];
        let relationships = vec![
            TableRelationship {
                from_table: "departments".to_string(),
                to_table: "employees".to_string(),
                relationship_type: RelationshipType::OneToMany,
                via_column: "dept_id".to_string(),
            }
        ];

        let explanation = generate_explanation(&tables, &relationships);

        assert!(explanation.contains("Relationships"));
        assert!(explanation.contains("departments → employees"));
        assert!(explanation.contains("1:N"));
    }

    #[test]
    fn test_analyze_normalization_simple() {
        let columns = vec![
            create_test_column("employee_id", "Numeric", 0, 5, vec!["1".to_string(), "2".to_string()]),
            create_test_column("name", "Text", 0, 5, vec!["Alice".to_string(), "Bob".to_string()]),
            create_test_column("department", "Text", 0, 2, vec!["Engineering".to_string(), "Sales".to_string()]),
        ];

        let result = analyze_normalization(&columns, "employees");

        assert!(!result.tables.is_empty(), "Should generate at least one table");
        assert!(!result.explanation.is_empty(), "Should generate explanation");
    }

    #[test]
    fn test_analyze_normalization_with_dates() {
        let columns = vec![
            create_test_column("user_id", "Numeric", 0, 10, vec!["1".to_string()]),
            create_test_column("name", "Text", 0, 10, vec!["Alice".to_string()]),
            create_test_column("created_date", "Text", 0, 10, vec!["2024-01-01".to_string()]),
            create_test_column("modified_date", "Text", 0, 10, vec!["2024-01-15".to_string()]),
        ];

        let result = analyze_normalization(&columns, "users");

        // Should create main table + activity table (2 or more date columns trigger activity table)
        assert!(result.tables.len() >= 1, "Should generate tables");

        // Check if any table is an activity table
        let has_activity_table = result.tables.iter().any(|t| t.name.contains("activity"));
        assert!(has_activity_table, "Should create activity table for multiple date columns");
    }
}
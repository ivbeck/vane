//! Vane backend — shared structs for Clothing, Weather, and Outfit (stylist).

use serde::{Deserialize, Serialize};

/// Clothing category (matches DB CHECK).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Top,
    Bottom,
    Shoes,
    Outerwear,
    Accessory,
    Other,
}

impl Category {
    pub const ALL: &'static [Category] = &[
        Category::Top,
        Category::Bottom,
        Category::Shoes,
        Category::Outerwear,
        Category::Accessory,
        Category::Other,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Top => "top",
            Category::Bottom => "bottom",
            Category::Shoes => "shoes",
            Category::Outerwear => "outerwear",
            Category::Accessory => "accessory",
            Category::Other => "other",
        }
    }
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::str::FromStr for Category {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "top" => Ok(Category::Top),
            "bottom" => Ok(Category::Bottom),
            "shoes" => Ok(Category::Shoes),
            "outerwear" => Ok(Category::Outerwear),
            "accessory" => Ok(Category::Accessory),
            "other" => Ok(Category::Other),
            _ => Err(format!("unknown category: {}", s)),
        }
    }
}

/// Clothing item as stored in DB / returned by API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clothing {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub color: String,
    pub material: Option<String>,
    pub image_path: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Request body for creating a clothing item.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateClothing {
    pub name: String,
    pub category: String,
    pub color: String,
    pub material: Option<String>,
    pub image_path: String,
}

/// Request body for updating a clothing item (all optional).
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateClothing {
    pub name: Option<String>,
    pub category: Option<String>,
    pub color: Option<String>,
    pub material: Option<String>,
    pub image_path: Option<String>,
}

/// Weather snapshot for the stylist and widget (Open-Meteo).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weather {
    pub temp_c: Option<f64>,
    pub rain: bool,
    pub wind_mps: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub humidity_pct: Option<u8>,
}

/// Occasion for outfit suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Occasion {
    Work,
    Date,
    Gym,
    Casual,
}

impl Occasion {
    pub fn as_str(&self) -> &'static str {
        match self {
            Occasion::Work => "work",
            Occasion::Date => "date",
            Occasion::Gym => "gym",
            Occasion::Casual => "casual",
        }
    }
}

impl std::str::FromStr for Occasion {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "work" => Ok(Occasion::Work),
            "date" => Ok(Occasion::Date),
            "gym" => Ok(Occasion::Gym),
            "casual" => Ok(Occasion::Casual),
            _ => Err(format!("unknown occasion: {}", s)),
        }
    }
}

/// Request body for suggest_outfit: weather + occasion (wardrobe list from DB).
#[derive(Debug, Clone, Deserialize)]
pub struct SuggestOutfitRequest {
    pub occasion: String,
    #[serde(default)]
    pub temp_c: Option<f64>,
    #[serde(default)]
    pub rain: Option<bool>,
    #[serde(default)]
    pub wind_mps: Option<f64>,
}

/// One selected item in the outfit of the day.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutfitItem {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
}

/// Stylist response: outfit of the day.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outfit {
    pub items: Vec<OutfitItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

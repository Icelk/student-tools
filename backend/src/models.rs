use poem_openapi::{Enum, Object};
use serde::{Deserialize, Serialize};
use time::Date;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Enum, Serialize, Deserialize)]
#[oai(rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Income,
    Expense,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
        }
    }
}

#[derive(Clone, Debug, Object)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub display_name: Option<String>,
    pub swish_phone: Option<String>,
}

#[derive(Clone, Debug, Object)]
pub struct Item {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub kind: ItemKind,
    /// Amount in SEK.
    pub amount: f64,
    pub category: Vec<String>,
    pub comment: String,
    pub recurring: bool,
    pub mutual: bool,
    pub transaction_date: Date,
    pub preview: bool,
    pub can_edit: bool,
}

#[derive(Clone, Debug, Object)]
pub struct CategorySuggestion {
    pub kind: ItemKind,
    pub category: Vec<String>,
}

#[derive(Clone, Debug, Object)]
pub struct Month {
    pub year: i32,
    pub month: u8,
    pub persisted: bool,
    pub items: Vec<Item>,
    pub suggestions: Vec<CategorySuggestion>,
}

#[derive(Clone, Debug, Object)]
pub struct CreateItem {
    pub kind: ItemKind,
    pub amount: f64,
    pub category: Vec<String>,
    pub comment: String,
    pub recurring: bool,
    pub mutual: bool,
    pub transaction_date: Option<Date>,
}

#[derive(Clone, Debug, Object)]
pub struct UpdateItem {
    pub amount: f64,
    pub category: Vec<String>,
    pub comment: String,
    pub recurring: bool,
    pub mutual: bool,
    pub transaction_date: Date,
}

#[derive(Clone, Debug, Object)]
pub struct LoginRequest {
    pub email: String,
}

#[derive(Clone, Debug, Object)]
pub struct Message {
    pub message: String,
}

#[derive(Clone, Debug, Object)]
pub struct UpdateAccount {
    pub display_name: Option<String>,
    pub swish_phone: Option<String>,
}

#[derive(Clone, Debug, Object)]
pub struct HouseholdMember {
    pub user_id: Uuid,
    pub email: String,
    pub display_name: Option<String>,
    pub swish_phone: Option<String>,
    pub share_basis_points: i32,
}

#[derive(Clone, Debug, Object)]
pub struct Household {
    pub id: Uuid,
    pub members: Vec<HouseholdMember>,
}

#[derive(Clone, Debug, Object)]
pub struct InviteHousehold {
    pub email: String,
}

#[derive(Clone, Debug, Object)]
pub struct UpdateShares {
    pub own_share_basis_points: i32,
}

#[derive(Clone, Debug, Object)]
pub struct Settlement {
    /// Positive when the current user should pay the other member, in SEK.
    pub amount: f64,
    pub recipient_name: Option<String>,
    pub recipient_phone: Option<String>,
    pub swish_url: Option<String>,
}

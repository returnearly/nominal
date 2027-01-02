use laravel::db::Order;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Serialize;

/// The search and sorting shared by admin lists.
#[laravel::query]
#[derive(Serialize)]
pub struct ListQuery {
    #[validate(max_length(200))]
    q: Option<String>,
    sort: Option<String>,
    #[validate(one_of(["asc", "desc"]))]
    dir: Option<String>,
}

impl ListQuery {
    pub fn search(&self) -> Option<&str> {
        search(self.q.as_deref())
    }

    pub fn sort(&self, columns: &[&'static str], default: (&'static str, bool)) -> Sort {
        Sort::new(self.sort.as_deref(), self.dir.as_deref(), columns, default)
    }
}

pub fn search(q: Option<&str>) -> Option<&str> {
    q.map(str::trim).filter(|q| !q.is_empty())
}

#[derive(Clone, Copy)]
pub struct Sort {
    pub column: &'static str,
    descending: bool,
}

impl Sort {
    /// Unknown columns fall back to the default order.
    pub fn new(
        sort: Option<&str>,
        dir: Option<&str>,
        columns: &[&'static str],
        (default, descending): (&'static str, bool),
    ) -> Self {
        let Some(&column) = columns.iter().find(|column| Some(**column) == sort) else {
            return Self {
                column: default,
                descending,
            };
        };

        Self {
            column,
            descending: dir == Some("desc"),
        }
    }

    pub fn order(self, (asc, desc): (Order, Order)) -> Order {
        if self.descending { desc } else { asc }
    }
}

/// Both directions of a column, for [`Sort::order`].
macro_rules! both {
    ($column:expr) => {
        ($column.asc(), $column.desc())
    };
}
pub(crate) use both;

#[laravel::input]
#[validate(authenticated)]
pub struct Selection {
    #[validate(required, max_items(100))]
    pub ids: Vec<Uuid>,
}

pub fn deleted(count: u64, one: &str, many: &str) -> laravel::Result<Redirect> {
    let noun = if count == 1 { one } else { many };

    super::toast(format!("Deleted {count} {noun}."), Redirect::back())
}

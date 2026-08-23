use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use color_eyre::eyre::{Context as _, bail};
use sqlx::PgPool;
use time::{Date, Month};
use tokio::fs;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default)]
pub struct ImportSummary {
    pub users: u64,
    pub items: u64,
    pub households: u64,
}

/// Imports the legacy account list and monthly text files. Imported item source keys make reruns safe.
pub async fn import_legacy(
    db: &PgPool,
    data_root: &Path,
    accounts_file: Option<&Path>,
) -> color_eyre::Result<ImportSummary> {
    let mut emails = HashSet::new();
    if let Some(path) = accounts_file
        && path.exists()
    {
        let bytes = fs::read(path)
            .await
            .wrap_err("failed to read legacy accounts")?;
        let (accounts, _): (HashMap<String, ([u8; 32], u128)>, usize) =
            bincode::decode_from_slice(&bytes, bincode::config::standard())
                .wrap_err("failed to decode legacy accounts")?;
        emails.extend(accounts.into_keys().map(|email| email.to_lowercase()));
    }
    let mut files = Vec::new();
    collect_files(data_root, &mut files)?;
    for path in &files {
        if let Some(email) = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|v| v.to_str())
        {
            emails.insert(email.to_lowercase());
        }
    }
    let mut summary = ImportSummary::default();
    let mut users = HashMap::new();
    for email in emails {
        let id:Uuid=sqlx::query_scalar("insert into users(id,email) values($1,$2) on conflict(email) do update set email=excluded.email returning id").bind(Uuid::new_v4()).bind(&email).fetch_one(db).await?;
        users.insert(email, id);
        summary.users += 1;
    }
    let mut sharing = HashSet::new();
    let mut mutual_sources = Vec::new();
    for path in files {
        let Some(owner_email) = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|v| v.to_str())
            .map(str::to_lowercase)
        else {
            continue;
        };
        let Some(&owner_id) = users.get(&owner_email) else {
            continue;
        };
        let Some((year, month)) = parse_filename(&path) else {
            continue;
        };
        let contents = fs::read_to_string(&path)
            .await
            .wrap_err_with(|| format!("failed to read {}", path.display()))?;
        let (shared, items) = parse_file(&contents)?;
        for email in shared {
            sharing.insert(ordered_pair(&owner_email, &email.to_lowercase()));
        }
        for (line, item) in items.into_iter().enumerate() {
            let source = format!("{}:{}", path.display(), line + 1);
            let kind = if item.category.first().is_some_and(|v| {
                v.eq_ignore_ascii_case("incomes") || v.eq_ignore_ascii_case("income")
            }) {
                "income"
            } else {
                "expense"
            };
            let category = if item.category.len() > 1 {
                item.category[1..].to_vec()
            } else {
                vec!["Other".into()]
            };
            let date = Date::from_calendar_date(year, Month::try_from(month)?, 1)?;
            sqlx::query("insert into month_category_suggestions(user_id,month,kind,path) values($1,$2,$3,$4) on conflict do nothing").bind(owner_id).bind(date).bind(kind).bind(&category).execute(db).await?;
            if item.suggestion_only {
                continue;
            }
            let is_mutual = item.flags.iter().any(|value| value == "mutual");
            let inserted=sqlx::query("insert into items(id,owner_id,kind,amount_ore,category,comment,is_recurring,is_mutual,transaction_date,legacy_source) values($1,$2,$3,$4,$5,$6,$7,false,$8,$9) on conflict(legacy_source) do nothing").bind(Uuid::new_v4()).bind(owner_id).bind(kind).bind((item.value*100.0).round() as i64).bind(&category).bind(item.comment).bind(item.flags.iter().any(|v|v=="repeat")).bind(date).bind(&source).execute(db).await?;
            if is_mutual {
                mutual_sources.push((owner_id, source));
            }
            if inserted.rows_affected() > 0 {
                summary.items += 1;
                sqlx::query(
                    "insert into budget_months(user_id,month) values($1,$2) on conflict do nothing",
                )
                .bind(owner_id)
                .bind(date)
                .execute(db)
                .await?;
            }
        }
    }
    for (a, b) in sharing {
        let (Some(&a_id), Some(&b_id)) = (users.get(&a), users.get(&b)) else {
            continue;
        };
        let occupied: bool = sqlx::query_scalar(
            "select exists(select 1 from household_members where user_id=$1 or user_id=$2)",
        )
        .bind(a_id)
        .bind(b_id)
        .fetch_one(db)
        .await?;
        if occupied {
            continue;
        }
        let household = Uuid::new_v4();
        let mut tx = db.begin().await?;
        sqlx::query("insert into households(id) values($1)")
            .bind(household)
            .execute(&mut *tx)
            .await?;
        sqlx::query("insert into household_members(household_id,user_id,share_basis_points) values($1,$2,5000),($1,$3,5000)").bind(household).bind(a_id).bind(b_id).execute(&mut *tx).await?;
        tx.commit().await?;
        summary.households += 1;
    }
    for (owner_id, source) in mutual_sources {
        sqlx::query("update items set is_mutual=true, household_id=(select household_id from household_members where user_id=$1) where legacy_source=$2 and exists(select 1 from household_members where user_id=$1)")
            .bind(owner_id).bind(source).execute(db).await?;
    }
    Ok(summary)
}

fn collect_files(root: &Path, out: &mut Vec<PathBuf>) -> color_eyre::Result<()> {
    if !root.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_files(&path, out)?
        } else if path.extension().is_some_and(|v| v == "txt") {
            out.push(path)
        }
    }
    Ok(())
}
fn parse_filename(path: &Path) -> Option<(i32, u8)> {
    let (year, month) = path.file_stem()?.to_str()?.split_once('-')?;
    Some((year.parse().ok()?, month.parse().ok()?))
}
fn ordered_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.into(), b.into())
    } else {
        (b.into(), a.into())
    }
}
struct LegacyItem {
    value: f64,
    flags: Vec<String>,
    category: Vec<String>,
    comment: String,
    suggestion_only: bool,
}
fn parse_file(value: &str) -> color_eyre::Result<(Vec<String>, Vec<LegacyItem>)> {
    let mut lines = value.lines();
    if lines.next() != Some("1") {
        bail!("unsupported legacy file version")
    }
    let mut shared = Vec::new();
    for line in lines.by_ref() {
        if line.is_empty() {
            break;
        }
        shared.push(line.into())
    }
    let mut items = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(5, ' ');
        let _ = parts.next();
        let Some(amount) = parts.next().and_then(|v| v.parse::<f64>().ok()) else {
            bail!("invalid legacy amount")
        };
        let raw_flags = parts.next().unwrap_or("");
        let suggestion_only = raw_flags.split(',').any(|flag| flag == "_empty_for_0");
        let flags = raw_flags
            .split(',')
            .filter(|v| !v.is_empty() && !v.starts_with('_'))
            .map(str::to_owned)
            .collect();
        let category = parts
            .next()
            .unwrap_or("")
            .replace('_', " ")
            .split('\0')
            .map(str::to_owned)
            .collect();
        let comment = parts.next().unwrap_or("").into();
        items.push(LegacyItem {
            value: amount,
            flags,
            category,
            comment,
            suggestion_only,
        })
    }
    Ok((shared, items))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_legacy() {
        let (s, i) =
            parse_file("1\na@b.se\n\nabc 12.5 repeat Expenses\0Food hello").expect("valid");
        assert_eq!(s, ["a@b.se"]);
        assert_eq!(i[0].category, ["Expenses", "Food"]);
        assert!(!i[0].suggestion_only);

        let (_, suggestions) =
            parse_file("1\n\nabc 0 ,_empty_for_0 Expenses\0Food\0Course ").expect("valid");
        assert!(suggestions[0].suggestion_only);
        assert_eq!(suggestions[0].category, ["Expenses", "Food", "Course"]);
    }
}

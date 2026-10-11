use std::{ops::Deref, sync::Arc, time::Duration as StdDuration};

use lettre::{AsyncTransport as _, Message as EmailMessage};
use poem::http::StatusCode;
use poem::web::cookie::{Cookie, SameSite};
use poem_openapi::auth::ApiKey;
use poem_openapi::param::{Path, Query};
use poem_openapi::payload::{Json, PlainText, Response};
use poem_openapi::{ApiResponse, OpenApi, SecurityScheme};
use sqlx::{PgConnection, Postgres, Transaction};
use time::{Date, Month as TimeMonth, OffsetDateTime};
use uuid::Uuid;

use crate::Context;
use crate::error::{ApiError, ApiResult};
use crate::models::{
    CategorySuggestion, CreateItem, Household, HouseholdMember, InviteHousehold, Item, ItemKind,
    LoginRequest, Message, Month, Settlement, UpdateAccount, UpdateItem, UpdateShares, User,
};

const SESSION_COOKIE: &str = "budget-session";

const DEFAULT_CATEGORY_TEMPLATE: &[(ItemKind, &[&str])] = &[
    (ItemKind::Expense, &["Food", "Course"]),
    (ItemKind::Expense, &["Presents"]),
    (ItemKind::Income, &["Cupons"]),
    (ItemKind::Income, &["Other"]),
    (ItemKind::Expense, &["Misc"]),
    (ItemKind::Expense, &["Food", "New year"]),
    (ItemKind::Expense, &["Food", "Course", "Taste"]),
    (ItemKind::Expense, &["Food", "Bread"]),
    (ItemKind::Expense, &["Food", "Dessert"]),
    (ItemKind::Expense, &["Brewing"]),
    (ItemKind::Expense, &["Health"]),
    (ItemKind::Expense, &["Food", "Course", "Protein"]),
    (ItemKind::Expense, &["Food", "Projects"]),
    (ItemKind::Expense, &["Student", "Bal"]),
    (ItemKind::Expense, &["Food", "Course", "Carbs"]),
    (ItemKind::Expense, &["Leisure"]),
    (ItemKind::Expense, &["Maintenance"]),
    (ItemKind::Expense, &["Food", "Wine"]),
    (ItemKind::Expense, &["Transport"]),
    (ItemKind::Expense, &["Parking"]),
    (ItemKind::Expense, &["Rent"]),
    (ItemKind::Expense, &["Food", "Base", "Spices"]),
    (ItemKind::Expense, &["Repair"]),
    (ItemKind::Expense, &["Home"]),
    (ItemKind::Expense, &["Savings"]),
    (ItemKind::Expense, &["Food"]),
    (ItemKind::Expense, &["Food", "Snack"]),
    (ItemKind::Expense, &["Food", "Breakfast"]),
    (ItemKind::Expense, &["Music"]),
    (ItemKind::Income, &["CSN"]),
    (ItemKind::Expense, &["Clothes"]),
    (ItemKind::Expense, &["Food", "Nuts"]),
    (ItemKind::Expense, &["Food", "Snack", "Elsa"]),
    (ItemKind::Income, &["Bidrag"]),
    (ItemKind::Expense, &["Drink"]),
    (ItemKind::Expense, &["Food", "Groups"]),
    (ItemKind::Income, &["Savings"]),
    (ItemKind::Expense, &["Food", "Baking"]),
    (ItemKind::Expense, &["Food", "Base"]),
    (ItemKind::Expense, &["Outdoors"]),
    (ItemKind::Expense, &["Food", "Course", "Salad"]),
    (ItemKind::Expense, &["Internet"]),
    (ItemKind::Expense, &["Insurance"]),
    (ItemKind::Expense, &["Kurslitteratur"]),
    (ItemKind::Expense, &["Hygene"]),
    (ItemKind::Income, &["Salary"]),
    (ItemKind::Income, &["Knytkalas"]),
    (ItemKind::Income, &["Sale"]),
    (ItemKind::Expense, &["Party"]),
    (ItemKind::Expense, &["Home", "Bookshelf"]),
    (ItemKind::Expense, &["Student"]),
    (ItemKind::Expense, &["Alcohol"]),
    (ItemKind::Expense, &["Beauty"]),
    (ItemKind::Expense, &["Gifts"]),
    (ItemKind::Expense, &["Cleaning"]),
];

#[derive(Clone)]
pub struct Api {
    pub context: Arc<Context>,
}

#[derive(Debug)]
struct AuthenticatedSession {
    user: User,
    token: String,
}

#[derive(Debug, SecurityScheme)]
#[oai(
    ty = "api_key",
    key_name = "budget-session",
    key_in = "cookie",
    checker = "Session::validate"
)]
struct Session(AuthenticatedSession);

impl Deref for Session {
    type Target = User;

    fn deref(&self) -> &Self::Target {
        &self.0.user
    }
}

impl Session {
    async fn validate(req: &poem::Request, api_key: ApiKey) -> poem::Result<AuthenticatedSession> {
        let context = req.data::<Arc<Context>>().ok_or_else(|| {
            tracing::error!("authentication context is not registered");
            poem::Error::from_status(StatusCode::INTERNAL_SERVER_ERROR)
        })?;
        let row = sqlx::query!(
            "select u.id,u.email,u.display_name,u.swish_phone
             from sessions s
             join users u on u.id=s.user_id
             where s.token_hash=$1 and s.expires_at>now()",
            hash_token(&api_key.key)
        )
        .fetch_optional(&context.db)
        .await
        .map_err(|error| {
            tracing::error!(?error, "session validation query failed");
            poem::Error::from_status(StatusCode::INTERNAL_SERVER_ERROR)
        })?;
        let user = row
            .map(|row| User {
                id: row.id,
                email: row.email,
                display_name: row.display_name,
                swish_phone: row.swish_phone,
            })
            .ok_or_else(|| poem::Error::from_status(StatusCode::UNAUTHORIZED))?;
        Ok(AuthenticatedSession {
            user,
            token: api_key.key,
        })
    }
}

#[derive(ApiResponse)]
enum VerifyResponse {
    #[oai(status = 303)]
    LoggedIn(
        PlainText<String>,
        #[oai(header = "location")] String,
        #[oai(header = "set-cookie")] String,
    ),
}

struct ItemRow {
    id: Uuid,
    owner_id: Uuid,
    owner_name: String,
    kind: String,
    amount_ore: i64,
    category: Vec<String>,
    comment: String,
    is_recurring: bool,
    is_mutual: bool,
    transaction_date: Date,
}

impl ItemRow {
    fn into_api(self, user_id: Uuid, preview: bool) -> Item {
        Item {
            id: self.id,
            owner_id: self.owner_id,
            owner_name: self.owner_name,
            kind: parse_kind(&self.kind),
            amount: ore_to_sek(self.amount_ore),
            category: self.category,
            comment: self.comment,
            recurring: self.is_recurring,
            mutual: self.is_mutual,
            transaction_date: self.transaction_date,
            preview,
            can_edit: self.owner_id == user_id,
        }
    }
}

#[OpenApi]
impl Api {
    #[oai(path = "/health", method = "get")]
    async fn health(&self) -> PlainText<&'static str> {
        PlainText("ok")
    }

    /// Sends a single-use login link without revealing whether the account exists.
    #[oai(path = "/auth/login", method = "post")]
    async fn request_login(&self, request: Json<LoginRequest>) -> ApiResult<Json<Message>> {
        let email = normalize_email(&request.email)?;
        self.create_and_send_token(&email, "login").await?;
        Ok(Json(Message {
            message: "Check your email for a login link.".into(),
        }))
    }

    /// Consumes a login link, creates the user when needed, and establishes a session.
    #[oai(path = "/auth/verify", method = "get")]
    async fn verify_login(&self, token: Query<String>) -> ApiResult<Response<VerifyResponse>> {
        let email = self.consume_email_token(&token, "login").await?;
        let user_id = sqlx::query_scalar!(
            "insert into users (id, email) values ($1, $2) on conflict (email) do update set email = excluded.email returning id",
            Uuid::new_v4(), email
        ).fetch_one(&self.context.db).await?;
        let raw_session = new_token();
        sqlx::query!("insert into sessions (token_hash, user_id, expires_at) values ($1, $2, now() + make_interval(days => $3))",
            hash_token(&raw_session), user_id,
            i32::try_from(self.context.config.session_days).unwrap_or(30)
        )
            .execute(&self.context.db).await?;
        let cookie = session_cookie(
            &raw_session,
            self.context.config.session_days,
            self.context.config.cookie_secure,
            &self.context.config.public_base_path,
        );
        Ok(Response::new(VerifyResponse::LoggedIn(
            PlainText("Login successful.".into()),
            format!("{}/", self.context.config.public_base_path),
            cookie,
        ))
        .status(StatusCode::SEE_OTHER))
    }

    #[oai(path = "/auth/logout", method = "post")]
    async fn logout(&self, session: Session) -> ApiResult<Response<Json<Message>>> {
        sqlx::query!(
            "delete from sessions where token_hash = $1",
            hash_token(&session.0.token)
        )
        .execute(&self.context.db)
        .await?;
        Ok(Response::new(Json(Message {
            message: "Logged out.".into(),
        }))
        .header(
            "set-cookie",
            expired_session_cookie(
                self.context.config.cookie_secure,
                &self.context.config.public_base_path,
            ),
        ))
    }

    #[oai(path = "/account", method = "get")]
    async fn account(&self, session: Session) -> ApiResult<Json<User>> {
        Ok(Json((*session).clone()))
    }

    #[oai(path = "/account", method = "patch")]
    async fn update_account(
        &self,
        session: Session,
        update: Json<UpdateAccount>,
    ) -> ApiResult<Json<User>> {
        validate_account(&update)?;
        let phone = update
            .swish_phone
            .as_deref()
            .map(normalize_phone)
            .transpose()?;
        let updated = sqlx::query!("update users set display_name = $2, swish_phone = $3 where id = $1 returning id, email, display_name, swish_phone",
            session.id, update.display_name.as_deref().map(str::trim).filter(|v| !v.is_empty()), phone
        ).fetch_one(&self.context.db).await?;
        Ok(Json(User {
            id: updated.id,
            email: updated.email,
            display_name: updated.display_name,
            swish_phone: updated.swish_phone,
        }))
    }

    #[oai(path = "/account/delete", method = "post")]
    async fn request_account_deletion(&self, session: Session) -> ApiResult<Json<Message>> {
        self.create_and_send_token(&session.email, "delete").await?;
        Ok(Json(Message {
            message: "Check your email to confirm account deletion.".into(),
        }))
    }

    #[oai(path = "/account/delete/confirm", method = "post")]
    async fn confirm_account_deletion(
        &self,
        token: Query<String>,
    ) -> ApiResult<Response<Json<Message>>> {
        let email = self.consume_email_token(&token, "delete").await?;
        sqlx::query!("delete from users where email = $1", email)
            .execute(&self.context.db)
            .await?;
        Ok(Response::new(Json(Message {
            message: "Account deleted.".into(),
        }))
        .header(
            "set-cookie",
            expired_session_cookie(
                self.context.config.cookie_secure,
                &self.context.config.public_base_path,
            ),
        ))
    }

    #[oai(path = "/months/:year/:month", method = "get")]
    async fn get_month(
        &self,
        session: Session,
        year: Path<i32>,
        month: Path<u8>,
    ) -> ApiResult<Json<Month>> {
        let (start, end) = month_range(*year, *month)?;
        self.import_previous_month_suggestions(session.id, start)
            .await?;
        let mut rows: Vec<_> = self
            .month_items(session.id, start, end)
            .await?
            .into_iter()
            .map(|row| (row, false))
            .collect();
        let persisted = sqlx::query_scalar!(
            "select exists(select 1 from budget_months where user_id=$1 and month=$2) as \"exists!\"", session.id, start
        )
        .fetch_one(&self.context.db)
        .await?;
        if !persisted {
            rows.extend(
                self.preview_items(session.id, start)
                    .await?
                    .into_iter()
                    .map(|row| (row, true)),
            );
        }
        let suggestions = self.category_suggestions(session.id, start).await?;
        Ok(Json(Month {
            year: *year,
            month: *month,
            persisted,
            items: rows
                .into_iter()
                .map(|(row, preview)| row.into_api(session.id, preview))
                .collect(),
            suggestions,
        }))
    }

    /// Adds the built-in category template to this month's saved suggestions.
    /// Calling repeatedly is idempotent and does not alter existing items.
    #[oai(path = "/months/:year/:month/template", method = "post")]
    async fn create_month_from_template(
        &self,
        session: Session,
        year: Path<i32>,
        month: Path<u8>,
    ) -> ApiResult<Json<Month>> {
        let (start, _end) = month_range(*year, *month)?;
        self.import_default_suggestions(session.id, start).await?;
        self.get_month(session, year, month).await
    }

    #[oai(path = "/months/:year/:month", method = "delete")]
    async fn reset_month(
        &self,
        session: Session,
        year: Path<i32>,
        month: Path<u8>,
    ) -> ApiResult<Json<Message>> {
        let (start, end) = month_range(*year, *month)?;
        let mut tx = self.context.db.begin().await?;
        sqlx::query!(
            "delete from settlement_transfers st
             using items i
             where i.settlement_transfer_id=st.id
               and i.owner_id=$1
               and i.transaction_date >= $2
               and i.transaction_date < $3",
            session.id,
            start,
            end
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!("delete from items where owner_id = $1 and transaction_date >= $2 and transaction_date < $3", session.id, start, end).execute(&mut *tx).await?;
        sqlx::query!(
            "delete from budget_months where user_id=$1 and month=$2",
            session.id,
            start
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Json(Message {
            message: "Month reset.".into(),
        }))
    }

    #[oai(path = "/items", method = "post")]
    async fn create_item(
        &self,
        session: Session,
        input: Json<CreateItem>,
    ) -> ApiResult<Json<Item>> {
        validate_item(input.amount, &input.category, &input.comment)?;
        let date = input
            .transaction_date
            .unwrap_or_else(|| OffsetDateTime::now_utc().date());
        let (prefixed_mutual, comment) = mutual_comment(&input.comment);
        let mutual = input.mutual || prefixed_mutual;
        let household_id = if mutual {
            Some(self.household_id(session.id).await?.ok_or_else(|| {
                ApiError::input("Join a household before adding mutual items.", "comment")
            })?)
        } else {
            None
        };
        let id = Uuid::new_v4();
        let month_start = date.replace_day(1).map_err(ApiError::internal)?;
        let previous = previous_month(month_start)?;
        let mut tx = self.context.db.begin().await?;
        let initialized = sqlx::query!(
            "insert into budget_months(user_id,month) values($1,$2) on conflict do nothing",
            session.id,
            month_start
        )
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0;
        if initialized {
            sqlx::query!(
                "insert into items (id,owner_id,household_id,kind,amount_ore,category,comment,is_recurring,is_mutual,transaction_date)
                 select gen_random_uuid(),owner_id,
                        case when is_mutual then (select household_id from household_members where user_id=$1) else null end,
                        kind,amount_ore,category,comment,true,
                        is_mutual and exists(select 1 from household_members where user_id=$1),$2
                 from items where owner_id=$1 and transaction_date >= $3 and transaction_date < $2 and is_recurring",
                session.id,
                month_start,
                previous
            )
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query!("insert into items (id, owner_id, household_id, kind, amount_ore, category, comment, is_recurring, is_mutual, transaction_date) values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)", id, session.id, household_id, input.kind.as_str(), sek_to_ore(input.amount)?, &input.category, comment, input.recurring, mutual, date).execute(&mut *tx).await?;
        tx.commit().await?;
        self.upsert_category(session.id, input.kind, &input.category, date)
            .await?;
        Ok(Json(self.item_by_id(session.id, id).await?))
    }

    #[oai(path = "/items/:id", method = "patch")]
    async fn update_item(
        &self,
        session: Session,
        id: Path<Uuid>,
        input: Json<UpdateItem>,
    ) -> ApiResult<Json<Item>> {
        let settlement_id = sqlx::query_scalar!(
            "select settlement_transfer_id from items where id=$1 and owner_id=$2",
            *id,
            session.id
        )
        .fetch_optional(&self.context.db)
        .await?;
        match settlement_id {
            None => return Err(ApiError::not_found("Item not found.")),
            Some(Some(_)) => {
                return Err(ApiError::conflict("Settlement items cannot be edited."));
            }
            Some(None) => {}
        }
        validate_item(input.amount, &input.category, &input.comment)?;
        let household_id = if input.mutual {
            Some(self.household_id(session.id).await?.ok_or_else(|| {
                ApiError::input("Join a household before marking items mutual.", "mutual")
            })?)
        } else {
            None
        };
        let kind = sqlx::query_scalar!("update items set amount_ore=$3, category=$4, comment=$5, is_recurring=$6, is_mutual=$7, household_id=$8, transaction_date=$9, updated_at=now() where id=$1 and owner_id=$2 returning kind", *id, session.id, sek_to_ore(input.amount)?, &input.category, input.comment.trim(), input.recurring, input.mutual, household_id, input.transaction_date).fetch_optional(&self.context.db).await?
            .ok_or_else(|| ApiError::not_found("Item not found."))?;
        let month_start = input
            .transaction_date
            .replace_day(1)
            .map_err(ApiError::internal)?;
        sqlx::query!(
            "insert into budget_months(user_id,month) values($1,$2) on conflict do nothing",
            session.id,
            month_start
        )
        .execute(&self.context.db)
        .await?;
        self.upsert_category(
            session.id,
            parse_kind(&kind),
            &input.category,
            input.transaction_date,
        )
        .await?;
        Ok(Json(self.item_by_id(session.id, *id).await?))
    }

    #[oai(path = "/items/:id", method = "delete")]
    async fn delete_item(&self, session: Session, id: Path<Uuid>) -> ApiResult<Json<Message>> {
        let mut tx = self.context.db.begin().await?;
        let settlement_id = sqlx::query_scalar!(
            "select settlement_transfer_id from items where id=$1 and owner_id=$2",
            *id,
            session.id
        )
        .fetch_optional(&mut *tx)
        .await?;
        match settlement_id {
            None => return Err(ApiError::not_found("Item not found.")),
            Some(Some(settlement_id)) => {
                sqlx::query!(
                    "delete from settlement_transfers where id=$1",
                    settlement_id
                )
                .execute(&mut *tx)
                .await?;
            }
            Some(None) => {
                sqlx::query!("delete from items where id=$1", *id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        Ok(Json(Message {
            message: "Item deleted. Paired settlement entries were also removed when applicable."
                .into(),
        }))
    }

    #[oai(path = "/household", method = "get")]
    async fn household(&self, session: Session) -> ApiResult<Json<Option<Household>>> {
        let Some(id) = self.household_id(session.id).await? else {
            return Ok(Json(None));
        };
        Ok(Json(Some(Household {
            id,
            members: self.household_members(id).await?,
        })))
    }

    #[oai(path = "/household/invite", method = "post")]
    async fn invite_household(
        &self,
        session: Session,
        invite: Json<InviteHousehold>,
    ) -> ApiResult<Json<Message>> {
        let email = normalize_email(&invite.email)?;
        if email == session.email {
            return Err(ApiError::input("You cannot invite yourself.", "email"));
        }
        let mut tx = self.context.db.begin().await?;
        let household_id = self.ensure_household(&mut tx, session.id).await?;
        let count = sqlx::query_scalar!(
            "select count(*) as \"count!\" from household_members where household_id=$1",
            household_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if count >= 2 {
            return Err(ApiError::conflict(
                "This household already has two members.",
            ));
        }
        self.claim_email_send(&email).await?;
        let token = new_token();
        sqlx::query!("insert into household_invites (token_hash, household_id, invited_email, invited_by, expires_at) values ($1,$2,$3,$4,now()+interval '7 days') on conflict (household_id, invited_email) do update set token_hash=excluded.token_hash, invited_by=excluded.invited_by, expires_at=excluded.expires_at", hash_token(&token), household_id, &email, session.id)
            .execute(&mut *tx).await?;
        tx.commit().await?;
        let link = format!(
            "{}/?household-invite={token}",
            self.context.config.public_base_url
        );
        self.send_email(&email, "Budget household invitation", &format!("You have been invited to share a budget. Log in, then open this link to accept:\n\n{link}")).await?;
        Ok(Json(Message {
            message: "Invitation sent.".into(),
        }))
    }

    #[oai(path = "/household/accept", method = "post")]
    async fn accept_household(
        &self,
        session: Session,
        token: Query<String>,
    ) -> ApiResult<Json<Household>> {
        let mut tx = self.context.db.begin().await?;
        let invite = sqlx::query!("delete from household_invites where token_hash=$1 and expires_at>now() returning household_id, invited_email", hash_token(&token))
            .fetch_optional(&mut *tx).await?.ok_or_else(|| ApiError::input("Invitation is invalid or expired.", "token"))?;
        sqlx::query!(
            "select id from households where id=$1 for update",
            invite.household_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if invite.invited_email != session.email {
            return Err(ApiError::forbidden(
                "This invitation was sent to another email address.",
            ));
        }
        if self.household_id_tx(&mut tx, session.id).await?.is_some() {
            return Err(ApiError::conflict("You already belong to a household."));
        }
        let count = sqlx::query_scalar!(
            "select count(*) as \"count!\" from household_members where household_id=$1",
            invite.household_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if count >= 2 {
            return Err(ApiError::conflict("This household is already full."));
        }
        sqlx::query!("insert into household_members (household_id,user_id,share_basis_points) values ($1,$2,5000)", invite.household_id, session.id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(Json(Household {
            id: invite.household_id,
            members: self.household_members(invite.household_id).await?,
        }))
    }

    #[oai(path = "/household/shares", method = "patch")]
    async fn update_shares(
        &self,
        session: Session,
        shares: Json<UpdateShares>,
    ) -> ApiResult<Json<Household>> {
        if !(0..=10_000).contains(&shares.own_share_basis_points) {
            return Err(ApiError::input(
                "Share must be between 0 and 10000 basis points.",
                "own_share_basis_points",
            ));
        }
        let household_id = self
            .household_id(session.id)
            .await?
            .ok_or_else(|| ApiError::not_found("Household not found."))?;
        let mut tx = self.context.db.begin().await?;
        sqlx::query!("update household_members set share_basis_points=$1 where household_id=$2 and user_id=$3", shares.own_share_basis_points, household_id, session.id).execute(&mut *tx).await?;
        sqlx::query!("update household_members set share_basis_points=$1 where household_id=$2 and user_id<>$3", 10_000-shares.own_share_basis_points, household_id, session.id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(Json(Household {
            id: household_id,
            members: self.household_members(household_id).await?,
        }))
    }

    #[oai(path = "/household/settlement/:year/:month", method = "get")]
    async fn settlement(
        &self,
        session: Session,
        year: Path<i32>,
        month: Path<u8>,
    ) -> ApiResult<Json<Settlement>> {
        let household_id = self
            .household_id(session.id)
            .await?
            .ok_or_else(|| ApiError::not_found("Household not found."))?;
        let members = self.household_members(household_id).await?;
        if members.len() != 2 {
            return Ok(Json(Settlement {
                amount: 0.0,
                recipient_name: None,
                recipient_phone: None,
                swish_url: None,
            }));
        }
        let (start, end) = month_range(*year, *month)?;
        let mut connection = self.context.db.acquire().await?;
        let amount_ore =
            calculate_settlement_amount(&mut connection, household_id, session.id, start, end)
                .await?;
        let other = members
            .iter()
            .find(|m| m.user_id != session.id)
            .ok_or_else(|| ApiError::internal("missing second household member"))?;
        let amount = ore_to_sek(amount_ore);
        let url = if amount_ore > 0 {
            other
                .swish_phone
                .as_deref()
                .map(|phone| swish_url(phone, amount, *year, *month))
        } else {
            None
        };
        Ok(Json(Settlement {
            amount,
            recipient_name: (amount_ore > 0).then(|| {
                other
                    .display_name
                    .clone()
                    .unwrap_or_else(|| other.email.clone())
            }),
            recipient_phone: (amount_ore > 0)
                .then(|| other.swish_phone.clone())
                .flatten(),
            swish_url: url,
        }))
    }

    /// Confirms a successful Swish payment and creates paired payer/recipient items.
    #[oai(path = "/household/settlement/:year/:month", method = "post")]
    async fn confirm_settlement(
        &self,
        session: Session,
        year: Path<i32>,
        month: Path<u8>,
    ) -> ApiResult<Json<Message>> {
        let household_id = self
            .household_id(session.id)
            .await?
            .ok_or_else(|| ApiError::not_found("Household not found."))?;
        let members = self.household_members(household_id).await?;
        let recipient = members
            .iter()
            .find(|member| member.user_id != session.id)
            .ok_or_else(|| ApiError::conflict("A second household member is required."))?;
        let (start, end) = month_range(*year, *month)?;
        let mut tx = self.context.db.begin().await?;
        sqlx::query!(
            "select id from households where id=$1 for update",
            household_id
        )
        .fetch_one(&mut *tx)
        .await?;
        let amount_ore =
            calculate_settlement_amount(&mut tx, household_id, session.id, start, end).await?;
        if amount_ore <= 0 {
            return Err(ApiError::conflict(
                "There is no outgoing payment to settle.",
            ));
        }

        let transfer_id = Uuid::new_v4();
        sqlx::query!("insert into settlement_transfers(id,household_id,payer_id,recipient_id,month,amount_ore) values($1,$2,$3,$4,$5,$6)", transfer_id, household_id, session.id, recipient.user_id, start, amount_ore)
            .execute(&mut *tx).await?;
        let payer_name = session.display_name.as_deref().unwrap_or(&session.email);
        let recipient_name = recipient
            .display_name
            .as_deref()
            .unwrap_or(&recipient.email);
        let pay_category = vec!["Settlement".to_owned(), "Pay".to_owned()];
        let receive_category = vec!["Settlement".to_owned(), "Receive".to_owned()];
        let pay_comment = format!(
            "Swish settlement paid to {recipient_name} for {}-{:02}",
            *year, *month
        );
        let receive_comment = format!(
            "Swish settlement received from {payer_name} for {}-{:02}",
            *year, *month
        );
        sqlx::query!("insert into items(id,owner_id,kind,amount_ore,category,comment,is_recurring,is_mutual,transaction_date,settlement_transfer_id) values($1,$2,'expense',$3,$4,$5,false,false,$6,$7),($8,$9,'income',$3,$10,$11,false,false,$6,$7)",
            Uuid::new_v4(), session.id, amount_ore, &pay_category, pay_comment,
            start, transfer_id, Uuid::new_v4(), recipient.user_id,
            &receive_category, receive_comment)
            .execute(&mut *tx).await?;
        sqlx::query!(
            "insert into budget_months(user_id,month) values($1,$3),($2,$3) on conflict do nothing",
            session.id,
            recipient.user_id,
            start
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!("insert into month_category_suggestions(user_id,month,kind,path) values($1,$3,'expense',$4),($2,$3,'income',$5) on conflict do nothing", session.id, recipient.user_id, start, &pay_category, &receive_category)
            .execute(&mut *tx).await?;
        tx.commit().await?;

        Ok(Json(Message {
            message: "Settlement payment recorded for both household members.".into(),
        }))
    }
}

impl Api {
    async fn create_and_send_token(&self, email: &str, purpose: &str) -> ApiResult<()> {
        self.claim_email_send(email).await?;
        sqlx::query!(
            "delete from login_tokens where email=$1 and purpose=$2",
            email,
            purpose
        )
        .execute(&self.context.db)
        .await?;
        let token = new_token();
        sqlx::query!("insert into login_tokens(token_hash,email,purpose,expires_at) values($1,$2,$3,now()+interval '15 minutes')", hash_token(&token), email, purpose).execute(&self.context.db).await?;
        let (subject, link) = if purpose == "delete" {
            (
                "Confirm Budget Planner account deletion",
                format!(
                    "{}/account/?delete-token={token}",
                    self.context.config.public_base_url
                ),
            )
        } else {
            (
                "Your Budget Planner login link",
                format!(
                    "{}/api/v1/auth/verify?token={token}",
                    self.context.config.public_base_url
                ),
            )
        };
        self.send_email(
            email,
            subject,
            &format!("Open this single-use link within 15 minutes:\n\n{link}"),
        )
        .await
    }
    async fn consume_email_token(&self, token: &str, purpose: &str) -> ApiResult<String> {
        sqlx::query_scalar!("delete from login_tokens where token_hash=$1 and purpose=$2 and expires_at>now() returning email", hash_token(token), purpose).fetch_optional(&self.context.db).await?.ok_or_else(|| ApiError::input("Link is invalid or expired.", "token"))
    }
    #[cfg(debug_assertions)]
    async fn claim_email_send(&self, _email: &str) -> ApiResult<()> {
        Ok(())
    }
    #[cfg(not(debug_assertions))]
    async fn claim_email_send(&self, email: &str) -> ApiResult<()> {
        let claimed = sqlx::query_scalar!(
            "insert into email_throttle(email,last_sent_at,window_started_at,send_count)
             values($1,now(),now(),1)
             on conflict(email) do update set
                last_sent_at=excluded.last_sent_at,
                window_started_at=case
                    when email_throttle.window_started_at <= excluded.last_sent_at-interval '1 minute'
                    then excluded.last_sent_at
                    else email_throttle.window_started_at
                end,
                send_count=case
                    when email_throttle.window_started_at <= excluded.last_sent_at-interval '1 minute'
                    then 1
                    else email_throttle.send_count+1
                end
             where email_throttle.window_started_at <= excluded.last_sent_at-interval '1 minute'
                or email_throttle.send_count < 3
             returning email",
            email,
        )
        .fetch_optional(&self.context.db)
        .await?;
        if claimed.is_none() {
            return Err(ApiError::throttled());
        }
        Ok(())
    }
    async fn send_email(&self, recipient: &str, subject: &str, text: &str) -> ApiResult<()> {
        let Some(sender) = &self.context.email_sender else {
            eprintln!(
                "Email delivery is not configured. Message for {recipient} ({subject}):\n{text}"
            );
            return Ok(());
        };
        let message = EmailMessage::builder()
            .from(sender.from.clone())
            .to(recipient
                .parse()
                .map_err(|e| ApiError::input(format!("Invalid email: {e}"), "email"))?)
            .subject(subject)
            .body(text.to_owned())
            .map_err(ApiError::internal)?;
        sender
            .transport
            .send(message)
            .await
            .map_err(ApiError::internal)?;
        Ok(())
    }
    async fn household_id(&self, user_id: Uuid) -> ApiResult<Option<Uuid>> {
        Ok(sqlx::query_scalar!(
            "select household_id from household_members where user_id=$1",
            user_id
        )
        .fetch_optional(&self.context.db)
        .await?)
    }
    async fn household_id_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
    ) -> ApiResult<Option<Uuid>> {
        Ok(sqlx::query_scalar!(
            "select household_id from household_members where user_id=$1",
            user_id
        )
        .fetch_optional(&mut **tx)
        .await?)
    }
    async fn ensure_household(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
    ) -> ApiResult<Uuid> {
        if let Some(id) = self.household_id_tx(tx, user_id).await? {
            return Ok(id);
        }
        let id = Uuid::new_v4();
        sqlx::query!("insert into households(id) values($1)", id)
            .execute(&mut **tx)
            .await?;
        sqlx::query!("insert into household_members(household_id,user_id,share_basis_points) values($1,$2,5000)", id, user_id).execute(&mut **tx).await?;
        Ok(id)
    }
    async fn household_members(&self, id: Uuid) -> ApiResult<Vec<HouseholdMember>> {
        let rows=sqlx::query!("select u.id,u.email,u.display_name,u.swish_phone,m.share_basis_points from household_members m join users u on u.id=m.user_id where m.household_id=$1 order by u.created_at", id).fetch_all(&self.context.db).await?;
        Ok(rows
            .into_iter()
            .map(|r| HouseholdMember {
                user_id: r.id,
                email: r.email,
                display_name: r.display_name,
                swish_phone: r.swish_phone,
                share_basis_points: r.share_basis_points,
            })
            .collect())
    }
    async fn month_items(&self, user_id: Uuid, start: Date, end: Date) -> ApiResult<Vec<ItemRow>> {
        Ok(sqlx::query_as!(ItemRow, "select i.id,i.owner_id,coalesce(u.display_name,u.email) as \"owner_name!\",i.kind,i.amount_ore,i.category,i.comment,i.is_recurring,i.is_mutual,i.transaction_date from items i join users u on u.id=i.owner_id where i.transaction_date >= $2 and i.transaction_date < $3 and (i.owner_id=$1 or i.household_id in(select household_id from household_members where user_id=$1)) order by i.transaction_date,i.created_at", user_id, start, end).fetch_all(&self.context.db).await?)
    }
    async fn preview_items(&self, user_id: Uuid, start: Date) -> ApiResult<Vec<ItemRow>> {
        Ok(sqlx::query_as!(ItemRow, "select i.id,i.owner_id,coalesce(u.display_name,u.email) as \"owner_name!\",i.kind,i.amount_ore,i.category,i.comment,i.is_recurring,i.is_mutual,$2::date as \"transaction_date!\" from items i join users u on u.id=i.owner_id where i.owner_id=$1 and i.transaction_date >= $3 and i.transaction_date<$2 and i.is_recurring order by i.transaction_date,i.created_at", user_id, start, previous_month(start)?).fetch_all(&self.context.db).await?)
    }
    async fn category_suggestions(
        &self,
        user_id: Uuid,
        start: Date,
    ) -> ApiResult<Vec<CategorySuggestion>> {
        let rows=sqlx::query!("select kind,path from month_category_suggestions where user_id=$1 and month=$2 order by kind,path", user_id, start).fetch_all(&self.context.db).await?;
        Ok(rows
            .into_iter()
            .map(|row| CategorySuggestion {
                kind: parse_kind(&row.kind),
                category: row.path,
            })
            .collect())
    }
    async fn import_previous_month_suggestions(&self, user_id: Uuid, month: Date) -> ApiResult<()> {
        sqlx::query!(
            "insert into month_category_suggestions(user_id,month,kind,path)
             select user_id,$2,kind,path
             from month_category_suggestions
             where user_id=$1 and month=$3
             on conflict do nothing",
            user_id,
            month,
            previous_month(month)?,
        )
        .execute(&self.context.db)
        .await?;
        Ok(())
    }
    async fn import_default_suggestions(&self, user_id: Uuid, month: Date) -> ApiResult<()> {
        let mut tx = self.context.db.begin().await?;
        for (kind, parts) in DEFAULT_CATEGORY_TEMPLATE {
            let path = parts
                .iter()
                .map(|part| (*part).to_owned())
                .collect::<Vec<_>>();
            sqlx::query!("insert into month_category_suggestions(user_id,month,kind,path) values($1,$2,$3,$4) on conflict do nothing", user_id, month, kind.as_str(), &path)
                .execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn upsert_category(
        &self,
        user_id: Uuid,
        kind: ItemKind,
        path: &[String],
        date: Date,
    ) -> ApiResult<()> {
        let month = date.replace_day(1).map_err(ApiError::internal)?;
        sqlx::query!("insert into month_category_suggestions(user_id,month,kind,path) values($1,$2,$3,$4) on conflict do nothing", user_id, month, kind.as_str(), path).execute(&self.context.db).await?;
        Ok(())
    }
    async fn item_by_id(&self, user_id: Uuid, id: Uuid) -> ApiResult<Item> {
        let row=sqlx::query_as!(ItemRow, "select i.id,i.owner_id,coalesce(u.display_name,u.email) as \"owner_name!\",i.kind,i.amount_ore,i.category,i.comment,i.is_recurring,i.is_mutual,i.transaction_date from items i join users u on u.id=i.owner_id where i.id=$1 and (i.owner_id=$2 or i.household_id in(select household_id from household_members where user_id=$2))", id, user_id).fetch_optional(&self.context.db).await?.ok_or_else(||ApiError::not_found("Item not found."))?;
        Ok(row.into_api(user_id, false))
    }
}

async fn calculate_settlement_amount(
    connection: &mut PgConnection,
    household_id: Uuid,
    user_id: Uuid,
    start: Date,
    end: Date,
) -> ApiResult<i64> {
    let total = sqlx::query_scalar!("select coalesce(sum(amount_ore),0)::bigint as \"total!\" from items where household_id=$1 and kind='expense' and transaction_date >= $2 and transaction_date < $3", household_id, start, end)
        .fetch_one(&mut *connection).await?;
    let paid = sqlx::query_scalar!("select coalesce(sum(amount_ore),0)::bigint as \"paid!\" from items where household_id=$1 and owner_id=$2 and kind='expense' and transaction_date >= $3 and transaction_date < $4", household_id, user_id, start, end)
        .fetch_one(&mut *connection).await?;
    let share_basis_points = sqlx::query_scalar!(
        "select share_basis_points from household_members where household_id=$1 and user_id=$2",
        household_id,
        user_id,
    )
    .fetch_optional(&mut *connection)
    .await?
    .ok_or_else(|| ApiError::internal("missing household member"))?;
    let transfer_adjustment = sqlx::query_scalar!(
        "select coalesce(sum(case when payer_id=$2 then -amount_ore when recipient_id=$2 then amount_ore else 0 end),0)::bigint as \"adjustment!\"
         from settlement_transfers
         where household_id=$1 and month=$3",
        household_id,
        user_id,
        start,
    )
    .fetch_one(&mut *connection)
    .await?;
    Ok(total.saturating_mul(i64::from(share_basis_points)) / 10_000 - paid + transfer_adjustment)
}

fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
fn hash_token(token: &str) -> Vec<u8> {
    blake3::hash(token.as_bytes()).as_bytes().to_vec()
}
fn normalize_email(email: &str) -> ApiResult<String> {
    let email = email.trim().to_lowercase();
    if email.len() > 254 || !email.contains('@') || email.contains(char::is_whitespace) {
        Err(ApiError::input("Enter a valid email address.", "email"))
    } else {
        Ok(email)
    }
}
fn normalize_phone(phone: &str) -> ApiResult<String> {
    let mut phone = phone.trim().replace([' ', '-'], "");
    if let Some(rest) = phone.strip_prefix("00") {
        phone = format!("+{rest}");
    }
    if phone.starts_with("07") {
        phone = format!("+46{}", &phone[1..]);
    }
    if !phone.starts_with('+')
        || !phone[1..].chars().all(|c| c.is_ascii_digit())
        || !(8..=16).contains(&phone.len())
    {
        Err(ApiError::input(
            "Enter a valid international phone number.",
            "swish_phone",
        ))
    } else {
        Ok(phone)
    }
}
fn validate_account(account: &UpdateAccount) -> ApiResult<()> {
    if account.display_name.as_ref().is_some_and(|v| v.len() > 100) {
        return Err(ApiError::input("Display name is too long.", "display_name"));
    }
    Ok(())
}
fn validate_item(amount: f64, category: &[String], comment: &str) -> ApiResult<()> {
    sek_to_ore(amount)?;
    if category.is_empty()
        || category.len() > 10
        || category
            .iter()
            .any(|p| p.trim().is_empty() || p.len() > 100)
    {
        return Err(ApiError::input(
            "Category must contain 1–10 non-empty parts.",
            "category",
        ));
    }
    if comment.len() > 1000 {
        return Err(ApiError::input("Comment is too long.", "comment"));
    }
    Ok(())
}
fn sek_to_ore(value: f64) -> ApiResult<i64> {
    if !value.is_finite() || !(0.0..=90_000_000_000_000.0).contains(&value) {
        return Err(ApiError::input(
            "Amount must be a finite, non-negative number.",
            "amount",
        ));
    }
    Ok((value * 100.0).round() as i64)
}
fn ore_to_sek(value: i64) -> f64 {
    value as f64 / 100.0
}
fn parse_kind(value: &str) -> ItemKind {
    if value == "income" {
        ItemKind::Income
    } else {
        ItemKind::Expense
    }
}
fn mutual_comment(comment: &str) -> (bool, &str) {
    comment
        .strip_prefix("m ")
        .map_or((false, comment.trim()), |rest| (true, rest.trim()))
}
fn month_range(year: i32, month: u8) -> ApiResult<(Date, Date)> {
    let month = TimeMonth::try_from(month)
        .map_err(|_| ApiError::input("Month must be between 1 and 12.", "month"))?;
    let start = Date::from_calendar_date(year, month, 1)
        .map_err(|_| ApiError::input("Invalid year.", "year"))?;
    let end = if month == TimeMonth::December {
        Date::from_calendar_date(year + 1, TimeMonth::January, 1)
    } else {
        Date::from_calendar_date(year, month.next(), 1)
    }
    .map_err(ApiError::internal)?;
    Ok((start, end))
}
fn previous_month(month: Date) -> ApiResult<Date> {
    if month.month() == TimeMonth::January {
        Date::from_calendar_date(month.year() - 1, TimeMonth::December, 1)
    } else {
        Date::from_calendar_date(month.year(), month.month().previous(), 1)
    }
    .map_err(ApiError::internal)
}
fn session_cookie(token: &str, days: i64, secure: bool, base_path: &str) -> String {
    let mut cookie = Cookie::new_with_str(SESSION_COOKIE, token);
    cookie.set_path(format!("{base_path}/"));
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Lax);
    cookie.set_secure(secure);
    cookie.set_max_age(StdDuration::from_secs(
        u64::try_from(days)
            .unwrap_or_default()
            .saturating_mul(86_400),
    ));
    cookie.to_string()
}
fn expired_session_cookie(secure: bool, base_path: &str) -> String {
    let mut cookie = Cookie::new_with_str(SESSION_COOKIE, "");
    cookie.set_path(format!("{base_path}/"));
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Lax);
    cookie.set_secure(secure);
    cookie.make_removal();
    cookie.to_string()
}
fn swish_url(phone: &str, amount: f64, year: i32, month: u8) -> String {
    let phone = phone.trim_start_matches('+');
    let data=serde_json::json!({"version":1,"payee":{"value":phone,"editable":false},"amount":{"value":amount,"editable":false},"message":{"value":format!("Budget settlement {year}-{month:02}"),"editable":false}}).to_string();
    format!("swish://payment?data={}", percent_encode(&data))
}
fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn money_rounds_to_ore() {
        assert_eq!(sek_to_ore(12.345).expect("valid"), 1235);
    }
    #[test]
    fn mutual_prefix_is_removed() {
        assert_eq!(mutual_comment("m groceries"), (true, "groceries"));
    }
    #[test]
    fn swedish_phone_is_normalized() {
        assert_eq!(
            normalize_phone("070-123 45 67").expect("valid"),
            "+46701234567"
        );
    }
    #[test]
    fn session_cookie_is_persistent() {
        let cookie =
            Cookie::parse(session_cookie("token", 30, false, "/budget")).expect("valid cookie");
        assert_eq!(cookie.value_str(), "token");
        assert_eq!(cookie.path(), Some("/budget/"));
        assert_eq!(cookie.max_age(), Some(StdDuration::from_secs(30 * 86_400)));
        assert!(cookie.http_only());
        assert_eq!(cookie.same_site(), Some(SameSite::Lax));
        assert!(!cookie.secure());
    }
    #[test]
    fn previous_month_crosses_year_boundary() {
        let january = Date::from_calendar_date(2026, TimeMonth::January, 1).expect("valid date");
        assert_eq!(
            previous_month(january).expect("previous month"),
            Date::from_calendar_date(2025, TimeMonth::December, 1).expect("valid date")
        );
    }
    #[test]
    fn default_category_template_has_no_duplicates() {
        let unique = DEFAULT_CATEGORY_TEMPLATE
            .iter()
            .map(|(kind, path)| format!("{}:{}", kind.as_str(), path.join("/")))
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(unique.len(), DEFAULT_CATEGORY_TEMPLATE.len());
        assert!(unique.contains("expense:Food/Course/Taste"));
        assert!(unique.contains("income:CSN"));
    }
}

create table users (
    id uuid primary key,
    email text not null unique check (email = lower(email)),
    display_name text,
    swish_phone text,
    created_at timestamptz not null default now()
);

create table login_tokens (
    token_hash bytea primary key,
    email text not null check (email = lower(email)),
    purpose text not null default 'login' check (purpose in ('login', 'delete')),
    expires_at timestamptz not null,
    created_at timestamptz not null default now()
);

create table email_throttle (
    email text primary key,
    last_sent_at timestamptz not null
);

create table sessions (
    token_hash bytea primary key,
    user_id uuid not null references users(id) on delete cascade,
    expires_at timestamptz not null,
    created_at timestamptz not null default now()
);
create index sessions_user_id_idx on sessions(user_id);

create table households (
    id uuid primary key,
    created_at timestamptz not null default now()
);

create table household_members (
    household_id uuid not null references households(id) on delete cascade,
    user_id uuid not null unique references users(id) on delete cascade,
    share_basis_points integer not null default 5000
        check (share_basis_points between 0 and 10000),
    primary key (household_id, user_id)
);

create table household_invites (
    token_hash bytea primary key,
    household_id uuid not null references households(id) on delete cascade,
    invited_email text not null check (invited_email = lower(invited_email)),
    invited_by uuid not null references users(id) on delete cascade,
    expires_at timestamptz not null,
    created_at timestamptz not null default now(),
    unique (household_id, invited_email)
);

create table categories (
    id uuid primary key,
    user_id uuid not null references users(id) on delete cascade,
    kind text not null check (kind in ('income', 'expense')),
    path text[] not null check (cardinality(path) > 0),
    last_used_on date not null,
    unique (user_id, kind, path)
);
create index categories_recent_idx on categories(user_id, last_used_on desc);

create table budget_months (
    user_id uuid not null references users(id) on delete cascade,
    month date not null check (extract(day from month) = 1),
    primary key (user_id, month)
);

create table items (
    id uuid primary key,
    owner_id uuid not null references users(id) on delete cascade,
    household_id uuid references households(id) on delete cascade,
    kind text not null check (kind in ('income', 'expense')),
    amount_ore bigint not null check (amount_ore >= 0),
    category text[] not null check (cardinality(category) > 0),
    comment text not null default '',
    is_recurring boolean not null default false,
    is_mutual boolean not null default false,
    transaction_date date not null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    legacy_source text unique,
    check ((is_mutual and household_id is not null) or (not is_mutual and household_id is null))
);
create index items_owner_month_idx on items(owner_id, transaction_date);
create index items_household_month_idx on items(household_id, transaction_date)
    where household_id is not null;

create table settlement_transfers (
    id uuid primary key,
    household_id uuid not null references households(id) on delete cascade,
    payer_id uuid not null references users(id) on delete cascade,
    recipient_id uuid not null references users(id) on delete cascade,
    month date not null check (extract(day from month) = 1),
    amount_ore bigint not null check (amount_ore > 0),
    created_at timestamptz not null default now(),
    check (payer_id <> recipient_id)
);

create index settlement_transfers_household_month_idx
    on settlement_transfers(household_id, month);

alter table items
    add column settlement_transfer_id uuid
        references settlement_transfers(id) on delete cascade;

create unique index items_settlement_transfer_kind_idx
    on items(settlement_transfer_id, kind)
    where settlement_transfer_id is not null;

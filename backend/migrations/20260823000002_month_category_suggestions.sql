create table month_category_suggestions (
    user_id uuid not null references users(id) on delete cascade,
    month date not null check (extract(day from month) = 1),
    kind text not null check (kind in ('income', 'expense')),
    path text[] not null check (cardinality(path) > 0),
    primary key (user_id, month, kind, path)
);

insert into month_category_suggestions (user_id, month, kind, path)
select user_id, date_trunc('month', last_used_on)::date, kind, path
from categories
on conflict do nothing;

insert into month_category_suggestions (user_id, month, kind, path)
select owner_id, date_trunc('month', transaction_date)::date, kind, category
from items
on conflict do nothing;

drop table categories;

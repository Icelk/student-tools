delete from items
where legacy_source is not null
  and amount_ore = 0
  and comment = '';

delete from budget_months b
where not exists (
    select 1
    from items i
    where i.owner_id = b.user_id
      and date_trunc('month', i.transaction_date)::date = b.month
);

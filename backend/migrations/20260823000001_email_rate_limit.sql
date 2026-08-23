alter table email_throttle
    add column window_started_at timestamptz,
    add column send_count integer;

update email_throttle
set window_started_at = last_sent_at,
    send_count = 1;

alter table email_throttle
    alter column window_started_at set not null,
    alter column window_started_at set default now(),
    alter column send_count set not null,
    alter column send_count set default 1,
    add constraint email_throttle_send_count_positive check (send_count > 0);

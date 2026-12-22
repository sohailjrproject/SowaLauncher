-- ============================================================================
-- Sowa currency migration: "Sowas" (v0.6)
-- Paste this whole file into Supabase Dashboard -> SQL Editor -> Run.
-- Safe to re-run. Run AFTER schema.sql. No real-money purchases anywhere.
--
-- Anti-cheat design:
--   * Clients can only READ their own wallet/inventory/transactions.
--   * Every balance change goes through a SECURITY DEFINER RPC that
--     validates amount, ownership and rate limits server-side.
--   * Direct INSERT/UPDATE/DELETE on wallet tables is revoked, so a
--     tampered client cannot mint Sowas with the publishable key.
-- ============================================================================

create table if not exists public.wallets (
  user_id        uuid primary key references public.profiles (id) on delete cascade,
  balance        bigint not null default 100 check (balance >= 0),
  equipped_trail text,
  last_daily     date,
  created_at     timestamptz not null default now(),
  updated_at     timestamptz not null default now()
);

create table if not exists public.items (
  id     text primary key,
  name   text not null,
  kind   text not null check (kind in ('hat', 'shirt', 'trail')),
  price  bigint not null check (price >= 0),
  active boolean not null default true
);

create table if not exists public.inventory (
  user_id    uuid not null references public.profiles (id) on delete cascade,
  item_id    text not null references public.items (id),
  created_at timestamptz not null default now(),
  primary key (user_id, item_id)
);

create table if not exists public.transactions (
  id         bigint generated always as identity primary key,
  user_id    uuid not null references public.profiles (id) on delete cascade,
  amount     bigint not null,
  kind       text not null,
  item_id    text references public.items (id),
  created_at timestamptz not null default now()
);
create index if not exists transactions_user_time_idx
  on public.transactions (user_id, created_at desc);

-- Catalog (must match crates/core/src/wallet.rs CATALOG)
insert into public.items (id, name, kind, price) values
  ('hat_cap_indigo',  'Indigo Cap',    'hat',   60),
  ('hat_crown_gold',  'Golden Crown',  'hat',   500),
  ('hat_party_pink',  'Party Hat',     'hat',   120),
  ('hat_crown_void',  'Void Crown',    'hat',   900),
  ('shirt_indigo',    'Indigo Shirt',  'shirt', 40),
  ('shirt_mint',      'Mint Shirt',    'shirt', 40),
  ('shirt_sunset',    'Sunset Shirt',  'shirt', 80),
  ('shirt_galaxy',    'Galaxy Shirt',  'shirt', 250),
  ('trail_spark',     'Spark Trail',   'trail', 150),
  ('trail_indigo',    'Indigo Trail',  'trail', 200),
  ('trail_rainbow',   'Rainbow Trail', 'trail', 600)
on conflict (id) do update
  set name = excluded.name, kind = excluded.kind, price = excluded.price, active = true;

-- ---- RLS: read-own only; writes only via RPCs below -------------------------
alter table public.wallets      enable row level security;
alter table public.items        enable row level security;
alter table public.inventory    enable row level security;
alter table public.transactions enable row level security;

drop policy if exists wallets_read_own on public.wallets;
create policy wallets_read_own on public.wallets
  for select to authenticated using (user_id = (select auth.uid()));

drop policy if exists items_public_read on public.items;
create policy items_public_read on public.items
  for select to anon, authenticated using (active);

drop policy if exists inventory_read_own on public.inventory;
create policy inventory_read_own on public.inventory
  for select to authenticated using (user_id = (select auth.uid()));

drop policy if exists transactions_read_own on public.transactions;
create policy transactions_read_own on public.transactions
  for select to authenticated using (user_id = (select auth.uid()));

revoke insert, update, delete on public.wallets, public.inventory, public.transactions
  from anon, authenticated;
revoke insert, update, delete on public.items from anon, authenticated;

-- ---- helpers ----------------------------------------------------------------
create or replace function public.wallet_json(p_user uuid)
returns jsonb
language sql
security definer
set search_path = public
as $$
  select jsonb_build_object(
    'balance', w.balance,
    'equipped_trail', w.equipped_trail,
    'owned', coalesce(
      (select jsonb_agg(i.item_id order by i.created_at)
         from public.inventory i where i.user_id = p_user),
      '[]'::jsonb)
  )
  from public.wallets w where w.user_id = p_user;
$$;

create or replace function public.ensure_wallet(p_user uuid)
returns void
language plpgsql
security definer
set search_path = public
as $$
begin
  insert into public.wallets (user_id) values (p_user)
  on conflict (user_id) do nothing;
end;
$$;

-- ---- RPCs (the only way balance changes) -------------------------------------
create or replace function public.get_wallet()
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare v_user uuid := auth.uid();
begin
  if v_user is null then raise exception 'not signed in'; end if;
  perform public.ensure_wallet(v_user);
  return public.wallet_json(v_user);
end;
$$;

create or replace function public.claim_daily()
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare v_user uuid := auth.uid(); v_last date;
begin
  if v_user is null then raise exception 'not signed in'; end if;
  perform public.ensure_wallet(v_user);
  select last_daily into v_last from public.wallets where user_id = v_user for update;
  if v_last = current_date then
    raise exception 'Daily Sowas already claimed - come back tomorrow!';
  end if;
  update public.wallets
     set balance = balance + 50, last_daily = current_date, updated_at = now()
   where user_id = v_user;
  insert into public.transactions (user_id, amount, kind)
  values (v_user, 50, 'daily');
  return public.wallet_json(v_user);
end;
$$;

-- Earn kinds with server-side amounts + daily caps (anti-farm).
create or replace function public.earn_sowas(p_kind text)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_user uuid := auth.uid();
  v_amount bigint;
  v_cap int;
  v_today int;
begin
  if v_user is null then raise exception 'not signed in'; end if;
  case p_kind
    when 'play'    then v_amount := 5;   v_cap := 20;  -- max 100/day from playing
    when 'win'     then v_amount := 25;  v_cap := 10;  -- max 250/day from wins
    when 'publish' then v_amount := 100; v_cap := 3;   -- max 300/day publishing
    else raise exception 'unknown earn kind';
  end case;
  perform public.ensure_wallet(v_user);
  perform 1 from public.wallets where user_id = v_user for update;
  select count(*) into v_today from public.transactions
   where user_id = v_user and kind = p_kind
     and created_at >= date_trunc('day', now());
  if v_today >= v_cap then
    return public.wallet_json(v_user); -- capped: no error, no mint
  end if;
  update public.wallets set balance = balance + v_amount, updated_at = now()
   where user_id = v_user;
  insert into public.transactions (user_id, amount, kind)
  values (v_user, v_amount, p_kind);
  return public.wallet_json(v_user);
end;
$$;

create or replace function public.buy_item(p_item_id text)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_user uuid := auth.uid();
  v_price bigint;
  v_balance bigint;
begin
  if v_user is null then raise exception 'not signed in'; end if;
  perform public.ensure_wallet(v_user);
  select price into v_price from public.items where id = p_item_id and active;
  if v_price is null then raise exception 'unknown item'; end if;
  if exists (select 1 from public.inventory
              where user_id = v_user and item_id = p_item_id) then
    return public.wallet_json(v_user); -- already owned: free no-op
  end if;
  select balance into v_balance from public.wallets
   where user_id = v_user for update;
  if v_balance < v_price then
    raise exception 'Need % Sowas, you have %. Claim your daily +50!', v_price, v_balance;
  end if;
  update public.wallets set balance = balance - v_price, updated_at = now()
   where user_id = v_user;
  insert into public.inventory (user_id, item_id) values (v_user, p_item_id);
  insert into public.transactions (user_id, amount, kind, item_id)
  values (v_user, -v_price, 'buy', p_item_id);
  return public.wallet_json(v_user);
end;
$$;

create or replace function public.equip_trail(p_item_id text)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare v_user uuid := auth.uid();
begin
  if v_user is null then raise exception 'not signed in'; end if;
  perform public.ensure_wallet(v_user);
  if p_item_id is not null and not exists (
    select 1 from public.inventory i
      join public.items it on it.id = i.item_id
     where i.user_id = v_user and i.item_id = p_item_id and it.kind = 'trail'
  ) then
    raise exception 'you do not own that trail';
  end if;
  update public.wallets set equipped_trail = p_item_id, updated_at = now()
   where user_id = v_user;
  return public.wallet_json(v_user);
end;
$$;

revoke all on function public.wallet_json(uuid) from public, anon, authenticated;
revoke all on function public.ensure_wallet(uuid) from public, anon, authenticated;
revoke all on function public.get_wallet() from public, anon, authenticated;
revoke all on function public.claim_daily() from public, anon, authenticated;
revoke all on function public.earn_sowas(text) from public, anon, authenticated;
revoke all on function public.buy_item(text) from public, anon, authenticated;
revoke all on function public.equip_trail(text) from public, anon, authenticated;
grant execute on function public.get_wallet() to authenticated;
grant execute on function public.claim_daily() to authenticated;
grant execute on function public.earn_sowas(text) to authenticated;
grant execute on function public.buy_item(text) to authenticated;
grant execute on function public.equip_trail(text) to authenticated;

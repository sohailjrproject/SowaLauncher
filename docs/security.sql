-- ============================================================================
-- Sowa security hardening migration (v0.7.1)
-- Paste this whole file into Supabase Dashboard -> SQL Editor -> Run.
-- Safe to re-run. Run AFTER schema.sql and currency.sql.
-- Fixes from the 2026-12-22 security audit:
--   1. SECURITY DEFINER helpers were likely anon-callable (revoke from
--      public does not remove Supabase's anon/authenticated grants).
--   2. earn_sowas daily cap was raceable (no row lock before counting).
--   3. Blocked users could delete the block row and re-request.
--   4. Host IPs world-readable forever via servers base table (anon).
--   5. Unbounded place_json/avatar blobs, no address format checks.
--   6. Profiles could be deleted + re-inserted (rename/ban evasion).
-- ============================================================================

-- 1. Lock down definer helpers + RPCs -----------------------------------------
revoke all on function public.wallet_json(uuid)   from public, anon, authenticated;
revoke all on function public.ensure_wallet(uuid) from public, anon, authenticated;
revoke all on function public.handle_new_user()   from public, anon, authenticated;
revoke all on function public.increment_game_plays(uuid) from public, anon;
revoke all on function public.get_wallet()        from public, anon;
revoke all on function public.claim_daily()       from public, anon;
revoke all on function public.earn_sowas(text)    from public, anon;
revoke all on function public.buy_item(text)      from public, anon;
revoke all on function public.equip_trail(text)   from public, anon;
grant execute on function public.increment_game_plays(uuid) to authenticated;
grant execute on function public.get_wallet()     to authenticated;
grant execute on function public.claim_daily()    to authenticated;
grant execute on function public.earn_sowas(text) to authenticated;
grant execute on function public.buy_item(text)   to authenticated;
grant execute on function public.equip_trail(text) to authenticated;

-- Currency tables: explicit grants (don't rely on default privileges).
revoke all on public.wallets, public.inventory, public.transactions, public.items
  from anon, authenticated;
grant select on public.wallets, public.inventory, public.transactions to authenticated;
grant select on public.items to anon, authenticated;

-- 2. earn_sowas: lock the wallet row BEFORE counting today's earns ------------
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
    when 'play'    then v_amount := 5;   v_cap := 20;
    when 'win'     then v_amount := 25;  v_cap := 10;
    when 'publish' then v_amount := 100; v_cap := 3;
    else raise exception 'unknown earn kind';
  end case;
  perform public.ensure_wallet(v_user);
  -- Serialize per user: parallel calls queue here, so the cap count
  -- below can't be raced.
  perform 1 from public.wallets where user_id = v_user for update;
  select count(*) into v_today from public.transactions
   where user_id = v_user and kind = p_kind
     and created_at >= date_trunc('day', now());
  if v_today >= v_cap then
    return public.wallet_json(v_user);
  end if;
  update public.wallets set balance = balance + v_amount, updated_at = now()
   where user_id = v_user;
  insert into public.transactions (user_id, amount, kind)
  values (v_user, v_amount, p_kind);
  return public.wallet_json(v_user);
end;
$$;
revoke all on function public.earn_sowas(text) from public, anon;
grant execute on function public.earn_sowas(text) to authenticated;

-- 3. Block bypass: blocked person must not delete the block -------------------
drop policy if exists friendships_delete_participants on public.friendships;
create policy friendships_delete_participants on public.friendships
  for delete to authenticated
  using (
    requester = (select auth.uid())
    or (addressee = (select auth.uid()) and status in ('pending', 'accepted'))
  );

-- 4. Servers: no anon reads (login required to play anyway), purge stale ------
revoke select on public.servers from anon;
drop policy if exists servers_public_read on public.servers;
create policy servers_public_read on public.servers
  for select to authenticated using (true);
delete from public.servers where last_heartbeat < now() - interval '5 minutes';

-- 5. Size caps + address format (defense in depth; client also validates) -----
do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'games_place_json_size') then
    alter table public.games add constraint games_place_json_size
      check (place_json is null or pg_column_size(place_json) <= 16777216);
  end if;
  if not exists (select 1 from pg_constraint where conname = 'profiles_avatar_size') then
    alter table public.profiles add constraint profiles_avatar_size
      check (avatar is null or pg_column_size(avatar) <= 4096);
  end if;
  if not exists (select 1 from pg_constraint where conname = 'servers_address_format') then
    alter table public.servers add constraint servers_address_format
      check (address ~ '^[0-9]{1,3}(\.[0-9]{1,3}){3}:[0-9]{1,5}$');
  end if;
  if not exists (select 1 from pg_constraint where conname = 'presence_address_format') then
    alter table public.presence add constraint presence_address_format
      check (server_address is null
             or server_address ~ '^[0-9]{1,3}(\.[0-9]{1,3}){3}:[0-9]{1,5}$');
  end if;
  if not exists (select 1 from pg_constraint where conname = 'presence_player_count_range') then
    alter table public.presence add constraint presence_player_count_range
      check (player_count between 0 and 50);
  end if;
end $$;

-- 6. No profile delete/re-insert (username is identity) -----------------------
revoke insert, delete on public.profiles from authenticated;
drop policy if exists profiles_insert_own on public.profiles;
drop policy if exists profiles_delete_own on public.profiles;

-- Verify afterwards (should all be false):
--   select has_function_privilege('anon','public.wallet_json(uuid)','EXECUTE');
--   select has_function_privilege('anon','public.earn_sowas(text)','EXECUTE');
--   select has_table_privilege('anon','public.servers','SELECT');

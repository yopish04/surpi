-- Survey multi-rover server (Supabase / PostgreSQL 15+)
-- Run once in the SQL editor of a new Supabase project. Then create the first drafter account:
--   insert into survey.accounts(name, role, token_hash)
--   values ('Drafter Utama', 'drafter', extensions.digest('DR-YOUR-SECRET-TOKEN', 'sha256'));
-- and put the project URL + anon key in rover-android/.../Defaults.java and desktop/src/server.rs.
--
-- Security model: the tables live in schema "survey", which the public API cannot reach (RLS on, no
-- policies, no grants). Apps call only the SECURITY DEFINER functions below; every one of them
-- checks the caller's token (sha256 stored, never the token itself) and role.

create extension if not exists pgcrypto with schema extensions;
create schema if not exists survey;
revoke all on schema survey from public, anon, authenticated;

create table survey.accounts (
  id uuid primary key default gen_random_uuid(),
  name text not null,
  role text not null check (role in ('drafter','rover')),
  token_hash bytea not null unique,
  active boolean not null default true,
  created_at timestamptz not null default now(),
  last_seen timestamptz
);

create table survey.jobs (
  id uuid primary key default gen_random_uuid(),
  name text not null unique,
  description text not null default '',
  coord jsonb not null default '{}'::jsonb,   -- {"type":"tm3","zone":"48.2","geoid":{...},"vertical":{...}}
  active boolean not null default true,
  created_at timestamptz not null default now()
);

create table survey.rover_status (
  account_id uuid primary key references survey.accounts(id) on delete cascade,
  job_id uuid references survey.jobs(id) on delete set null,
  lat double precision, lon double precision, h double precision,
  n double precision, e double precision, z double precision,
  solution int, hrms real, vrms real, pdop real, sats int, age real,
  ant_height real, battery int, receiver text,
  updated_at timestamptz not null default now()
);

create table survey.points (
  id uuid primary key default gen_random_uuid(),
  job_id uuid not null references survey.jobs(id) on delete cascade,
  client_uid text not null unique,                 -- set by the phone: offline re-sends never duplicate
  account_id uuid references survey.accounts(id) on delete set null,
  rover_name text not null default '',
  name text not null, code text not null default '',
  n double precision, e double precision, z double precision,
  lat double precision, lon double precision, h double precision,
  ant_height real, solution int, hrms real, vrms real, pdop real, sats int,
  epochs int not null default 1,
  kind text not null default 'survey',
  target_name text, dn double precision, de double precision, dz double precision,
  measured_at timestamptz not null default now(),
  created_at timestamptz not null default now(),
  z_raw double precision,                          -- height after the geoid, before the benchmark fit
  geoid_n double precision,
  height_src text,
  geom text not null default 'point',              -- point | line | polygon
  feature text not null default '',                -- name of the line / polygon the point belongs to
  n_raw double precision, e_raw double precision   -- grid before the local (horizontal) calibration
);
create index on survey.points (job_id, created_at);

create table survey.design_points (
  id uuid primary key default gen_random_uuid(),
  job_id uuid not null references survey.jobs(id) on delete cascade,
  name text not null, code text not null default '',
  n double precision not null, e double precision not null, z double precision,
  note text not null default '',
  created_at timestamptz not null default now(),
  unique (job_id, name)
);

create table survey.design_lines (
  id uuid primary key default gen_random_uuid(),
  job_id uuid not null references survey.jobs(id) on delete cascade,
  name text not null,
  vertices jsonb not null,                         -- [[n,e,z], ...]
  created_at timestamptz not null default now(),
  unique (job_id, name)
);

create table survey.job_files (
  id uuid primary key default gen_random_uuid(),
  job_id uuid not null references survey.jobs(id) on delete cascade,
  file_name text not null, mime text not null default 'application/octet-stream',
  size int not null, content_b64 text not null,
  created_at timestamptz not null default now(),
  point_uid text,                                  -- photo of a measured point (set by the rover)
  rover_name text
);

alter table survey.accounts enable row level security;
alter table survey.jobs enable row level security;
alter table survey.rover_status enable row level security;
alter table survey.points enable row level security;
alter table survey.design_points enable row level security;
alter table survey.design_lines enable row level security;
alter table survey.job_files enable row level security;

-- ===================== helpers (not exposed) =====================

CREATE OR REPLACE FUNCTION survey.auth(p_token text, p_role text DEFAULT NULL::text)
 RETURNS survey.accounts LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare a survey.accounts;
begin
  select * into a from survey.accounts
   where token_hash = extensions.digest(coalesce(p_token,''), 'sha256') and active;
  if not found then raise exception 'Token tidak valid atau akun dinonaktifkan' using errcode = '28000'; end if;
  if p_role is not null and a.role <> p_role then
    raise exception 'Hanya untuk akun %', p_role using errcode = '42501';
  end if;
  update survey.accounts set last_seen = now() where id = a.id;
  return a;
end $function$;

CREATE OR REPLACE FUNCTION survey.new_token(p_role text)
 RETURNS text LANGUAGE sql SET search_path TO 'survey', 'extensions'
AS $function$
  select (case when p_role = 'drafter' then 'DR-' else 'RV-' end)
         || upper(encode(extensions.gen_random_bytes(12), 'hex'))
$function$;

-- ===================== accounts =====================

CREATE OR REPLACE FUNCTION public.whoami(p_token text)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare a survey.accounts;
begin a := survey.auth(p_token);
  return json_build_object('id', a.id, 'name', a.name, 'role', a.role);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_create_account(p_token text, p_name text, p_role text)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare t text; nid uuid;
begin perform survey.auth(p_token, 'drafter');
  if coalesce(trim(p_name),'') = '' then raise exception 'Nama akun kosong'; end if;
  t := survey.new_token(p_role);
  insert into survey.accounts(name, role, token_hash) values (trim(p_name), p_role, extensions.digest(t,'sha256')) returning id into nid;
  return json_build_object('id', nid, 'token', t);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_reset_token(p_token text, p_id uuid)
 RETURNS text LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare t text; r text;
begin perform survey.auth(p_token, 'drafter');
  select role into r from survey.accounts where id = p_id;
  if r is null then raise exception 'Akun tidak ditemukan'; end if;
  t := survey.new_token(r);
  update survey.accounts set token_hash = extensions.digest(t,'sha256') where id = p_id;
  return t;
end $function$;

CREATE OR REPLACE FUNCTION public.admin_set_account_active(p_token text, p_id uuid, p_active boolean)
 RETURNS void LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare me survey.accounts;
begin me := survey.auth(p_token, 'drafter');
  if p_id = me.id and not p_active then raise exception 'Tidak bisa menonaktifkan akun sendiri'; end if;
  update survey.accounts set active = p_active where id = p_id;
end $function$;

CREATE OR REPLACE FUNCTION public.admin_list_accounts(p_token text)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token, 'drafter');
  return coalesce((select json_agg(json_build_object('id',id,'name',name,'role',role,'active',active,
     'created_at',created_at,'last_seen',last_seen) order by role, name) from survey.accounts), '[]'::json);
end $function$;

-- ===================== jobs =====================

CREATE OR REPLACE FUNCTION public.list_jobs(p_token text)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare a survey.accounts;
begin a := survey.auth(p_token);
  return coalesce((select json_agg(json_build_object('id',j.id,'name',j.name,'description',j.description,
      'coord',j.coord,'active',j.active,'created_at',j.created_at,
      'points',(select count(*) from survey.points p where p.job_id=j.id),
      'design_points',(select count(*) from survey.design_points d where d.job_id=j.id)) order by j.created_at desc)
    from survey.jobs j where a.role = 'drafter' or j.active), '[]'::json);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_save_job(p_token text, p_id uuid, p_name text, p_description text, p_coord jsonb, p_active boolean)
 RETURNS uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare jid uuid;
begin perform survey.auth(p_token, 'drafter');
  if p_id is null then
    insert into survey.jobs(name, description, coord, active)
    values (trim(p_name), coalesce(p_description,''), coalesce(p_coord,'{}'::jsonb), coalesce(p_active,true)) returning id into jid;
  else
    update survey.jobs set name = trim(p_name), description = coalesce(p_description,''),
      coord = coalesce(p_coord,'{}'::jsonb), active = coalesce(p_active,true) where id = p_id returning id into jid;
    if jid is null then raise exception 'Pekerjaan tidak ditemukan'; end if;
  end if;
  return jid;
end $function$;

CREATE OR REPLACE FUNCTION public.admin_delete_job(p_token text, p_id uuid)
 RETURNS void LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token, 'drafter'); delete from survey.jobs where id = p_id; end $function$;

-- ===================== rover live status =====================

CREATE OR REPLACE FUNCTION public.rover_push_status(p_token text, p_job uuid, p jsonb)
 RETURNS void LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare a survey.accounts;
begin a := survey.auth(p_token, 'rover');
  insert into survey.rover_status as s (account_id, job_id, lat, lon, h, n, e, z, solution, hrms, vrms, pdop, sats, age, ant_height, battery, receiver, updated_at)
  values (a.id, p_job, (p->>'lat')::float8, (p->>'lon')::float8, (p->>'h')::float8,
          (p->>'n')::float8, (p->>'e')::float8, (p->>'z')::float8, (p->>'solution')::int,
          (p->>'hrms')::real, (p->>'vrms')::real, (p->>'pdop')::real, (p->>'sats')::int, (p->>'age')::real,
          (p->>'ant_height')::real, (p->>'battery')::int, p->>'receiver', now())
  on conflict (account_id) do update set job_id = excluded.job_id, lat = excluded.lat, lon = excluded.lon, h = excluded.h,
     n = excluded.n, e = excluded.e, z = excluded.z, solution = excluded.solution, hrms = excluded.hrms, vrms = excluded.vrms,
     pdop = excluded.pdop, sats = excluded.sats, age = excluded.age, ant_height = excluded.ant_height,
     battery = excluded.battery, receiver = excluded.receiver, updated_at = now();
end $function$;

CREATE OR REPLACE FUNCTION public.list_rover_status(p_token text, p_job uuid)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token);
  return coalesce((select json_agg(json_build_object('account_id',s.account_id,'rover',a.name,'job_id',s.job_id,
      'lat',s.lat,'lon',s.lon,'h',s.h,'n',s.n,'e',s.e,'z',s.z,'solution',s.solution,'hrms',s.hrms,'vrms',s.vrms,
      'pdop',s.pdop,'sats',s.sats,'age',s.age,'ant_height',s.ant_height,'battery',s.battery,'receiver',s.receiver,
      'updated_at',s.updated_at,'seconds_ago',extract(epoch from now()-s.updated_at)::int) order by a.name)
    from survey.rover_status s join survey.accounts a on a.id = s.account_id
    where p_job is null or s.job_id = p_job), '[]'::json);
end $function$;

-- ===================== measured points =====================

CREATE OR REPLACE FUNCTION public.rover_add_points(p_token text, p_job uuid, p_points jsonb)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare a survey.accounts; x jsonb; accepted text[] := '{}';
begin a := survey.auth(p_token, 'rover');
  if not exists (select 1 from survey.jobs where id = p_job) then raise exception 'Pekerjaan tidak ditemukan'; end if;
  for x in select * from jsonb_array_elements(p_points) loop
    insert into survey.points(job_id, client_uid, account_id, rover_name, name, code, n, e, z, lat, lon, h, ant_height,
       solution, hrms, vrms, pdop, sats, epochs, kind, target_name, dn, de, dz, measured_at, z_raw, geoid_n, height_src,
       geom, feature, n_raw, e_raw)
    values (p_job, x->>'uid', a.id, a.name, x->>'name', coalesce(x->>'code',''),
       (x->>'n')::float8, (x->>'e')::float8, (x->>'z')::float8, (x->>'lat')::float8, (x->>'lon')::float8, (x->>'h')::float8,
       (x->>'ant_height')::real, (x->>'solution')::int, (x->>'hrms')::real, (x->>'vrms')::real, (x->>'pdop')::real,
       (x->>'sats')::int, coalesce((x->>'epochs')::int,1), coalesce(x->>'kind','survey'), x->>'target_name',
       (x->>'dn')::float8, (x->>'de')::float8, (x->>'dz')::float8, coalesce((x->>'measured_at')::timestamptz, now()),
       (x->>'z_raw')::float8, (x->>'geoid_n')::float8, x->>'height_src',
       coalesce(x->>'geom','point'), coalesce(x->>'feature',''), (x->>'n_raw')::float8, (x->>'e_raw')::float8)
    on conflict (client_uid) do nothing;
    accepted := accepted || (x->>'uid');
  end loop;
  return to_json(accepted);
end $function$;

CREATE OR REPLACE FUNCTION public.list_points(p_token text, p_job uuid, p_since timestamp with time zone)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token);
  return coalesce((select json_agg(json_build_object('id',id,'uid',client_uid,'rover',rover_name,'name',name,'code',code,
      'n',n,'e',e,'z',z,'lat',lat,'lon',lon,'h',h,'ant_height',ant_height,'solution',solution,'hrms',hrms,'vrms',vrms,
      'pdop',pdop,'sats',sats,'epochs',epochs,'kind',kind,'target_name',target_name,'dn',dn,'de',de,'dz',dz,
      'z_raw',z_raw,'geoid_n',geoid_n,'height_src',height_src,
      'geom',geom,'feature',feature,'n_raw',n_raw,'e_raw',e_raw,
      'measured_at',measured_at,'created_at',created_at) order by created_at)
    from (select * from survey.points where job_id = p_job and (p_since is null or created_at > p_since)
          order by created_at limit 20000) q), '[]'::json);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_delete_points(p_token text, p_ids uuid[])
 RETURNS integer LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare c int;
begin perform survey.auth(p_token, 'drafter');
  delete from survey.points where id = any(p_ids); get diagnostics c = row_count; return c;
end $function$;

-- ===================== stakeout design =====================

CREATE OR REPLACE FUNCTION public.admin_put_design_points(p_token text, p_job uuid, p_points jsonb, p_replace boolean)
 RETURNS integer LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare c int;
begin perform survey.auth(p_token, 'drafter');
  if p_replace then delete from survey.design_points where job_id = p_job; end if;
  insert into survey.design_points(job_id, name, code, n, e, z, note)
  select p_job, x->>'name', coalesce(x->>'code',''), (x->>'n')::float8, (x->>'e')::float8, (x->>'z')::float8, coalesce(x->>'note','')
    from jsonb_array_elements(p_points) x
  on conflict (job_id, name) do update set code = excluded.code, n = excluded.n, e = excluded.e, z = excluded.z, note = excluded.note;
  get diagnostics c = row_count; return c;
end $function$;

CREATE OR REPLACE FUNCTION public.list_design_points(p_token text, p_job uuid)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token);
  return coalesce((select json_agg(json_build_object('id',id,'name',name,'code',code,'n',n,'e',e,'z',z,'note',note) order by name)
    from survey.design_points where job_id = p_job), '[]'::json);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_delete_design_points(p_token text, p_job uuid, p_names text[])
 RETURNS integer LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare c int;
begin perform survey.auth(p_token, 'drafter');
  delete from survey.design_points where job_id = p_job and (p_names is null or name = any(p_names));
  get diagnostics c = row_count; return c;
end $function$;

CREATE OR REPLACE FUNCTION public.admin_put_design_line(p_token text, p_job uuid, p_name text, p_vertices jsonb)
 RETURNS uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare lid uuid;
begin perform survey.auth(p_token, 'drafter');
  if jsonb_array_length(p_vertices) < 2 then raise exception 'Garis butuh minimal 2 titik'; end if;
  insert into survey.design_lines(job_id, name, vertices) values (p_job, trim(p_name), p_vertices)
  on conflict (job_id, name) do update set vertices = excluded.vertices returning id into lid;
  return lid;
end $function$;

CREATE OR REPLACE FUNCTION public.list_design_lines(p_token text, p_job uuid)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token);
  return coalesce((select json_agg(json_build_object('id',id,'name',name,'vertices',vertices) order by name)
    from survey.design_lines where job_id = p_job), '[]'::json);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_delete_design_line(p_token text, p_id uuid)
 RETURNS void LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token, 'drafter'); delete from survey.design_lines where id = p_id; end $function$;

-- ===================== files for the crews =====================

CREATE OR REPLACE FUNCTION public.admin_put_file(p_token text, p_job uuid, p_name text, p_mime text, p_b64 text)
 RETURNS uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare fid uuid; sz int;
begin perform survey.auth(p_token, 'drafter');
  sz := (length(p_b64) * 3) / 4;
  if sz > 8 * 1024 * 1024 then raise exception 'File terlalu besar (maks 8 MB)'; end if;
  insert into survey.job_files(job_id, file_name, mime, size, content_b64)
  values (p_job, p_name, coalesce(p_mime,'application/octet-stream'), sz, p_b64) returning id into fid;
  return fid;
end $function$;

CREATE OR REPLACE FUNCTION public.list_files(p_token text, p_job uuid)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token);
  return coalesce((select json_agg(json_build_object('id',id,'file_name',file_name,'mime',mime,'size',size,'created_at',created_at,
      'point_uid',point_uid,'rover',rover_name) order by created_at desc)
    from survey.job_files where job_id = p_job), '[]'::json);
end $function$;

-- a rover attaches a photo to one of its points; sending the same photo again does nothing
CREATE OR REPLACE FUNCTION public.rover_add_photo(p_token text, p_job uuid, p_point_uid text, p_name text, p_b64 text)
 RETURNS uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
declare a survey.accounts; fid uuid; sz int;
begin a := survey.auth(p_token, 'rover');
  if not exists (select 1 from survey.jobs where id = p_job) then raise exception 'Pekerjaan tidak ditemukan'; end if;
  if coalesce(p_point_uid,'') = '' or coalesce(p_name,'') = '' then raise exception 'Foto tanpa titik'; end if;
  sz := (length(p_b64) * 3) / 4;
  if sz > 3 * 1024 * 1024 then raise exception 'Foto terlalu besar (maks 3 MB)'; end if;
  select id into fid from survey.job_files where job_id = p_job and point_uid = p_point_uid and file_name = p_name;
  if fid is not null then return fid; end if;
  insert into survey.job_files(job_id, file_name, mime, size, content_b64, point_uid, rover_name)
  values (p_job, p_name, 'image/jpeg', sz, p_b64, p_point_uid, a.name) returning id into fid;
  return fid;
end $function$;

CREATE OR REPLACE FUNCTION public.get_file(p_token text, p_id uuid)
 RETURNS json LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token);
  return (select json_build_object('id',id,'file_name',file_name,'mime',mime,'size',size,'content_b64',content_b64)
    from survey.job_files where id = p_id);
end $function$;

CREATE OR REPLACE FUNCTION public.admin_delete_file(p_token text, p_id uuid)
 RETURNS void LANGUAGE plpgsql SECURITY DEFINER SET search_path TO 'survey', 'extensions'
AS $function$
begin perform survey.auth(p_token, 'drafter'); delete from survey.job_files where id = p_id; end $function$;

-- ===================== grants: only the API functions are callable =====================

revoke all on all functions in schema survey from public, anon, authenticated;
do $$ declare f record; begin
  for f in select p.oid::regprocedure as sig from pg_proc p join pg_namespace n on n.oid = p.pronamespace
           where n.nspname = 'public' and p.proname in ('whoami','admin_create_account','admin_reset_token','admin_set_account_active',
             'admin_list_accounts','list_jobs','admin_save_job','admin_delete_job','rover_push_status','list_rover_status',
             'rover_add_points','list_points','admin_delete_points','admin_put_design_points','list_design_points',
             'admin_delete_design_points','admin_put_design_line','list_design_lines','admin_delete_design_line',
             'admin_put_file','list_files','get_file','admin_delete_file','rover_add_photo') loop
    execute format('revoke all on function %s from public', f.sig);
    execute format('grant execute on function %s to anon, authenticated', f.sig);
  end loop; end $$;

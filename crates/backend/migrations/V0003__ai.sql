-- AI (plan backend-postgres §3.4, BE2): provider profiles, activation
-- evidence and permission modes (moved once from the Turso files), and the
-- operator's saved bots with the tasks each is for. No credential is ever
-- stored here: these are non-secret settings only.
create schema ai;

-- A local or custom AI the operator configured. The key is the one the
-- profile was made with (`local-<micros>`), kept across the move.
create table ai.provider_profiles (
    key          text primary key,
    kind         text not null check (kind in ('local', 'custom')),
    display_name text not null,
    endpoint     text not null,
    model        text not null,
    created_at   timestamptz not null default now(),
    updated_at   timestamptz not null default now()
);

-- The last activation evidence per provider: one row, replaced each time.
create table ai.provider_activations (
    provider_id    text primary key,
    attempt_id     bigint,
    state          text not null check (state in ('ready', 'signed_out', 'failed')),
    client_version text not null,
    auth_method    text not null,
    validated_at   timestamptz,
    failure_class  text,
    updated_at     timestamptz not null default now()
);

create table ai.provider_settings (
    provider_id     text primary key,
    permission_mode text not null,
    updated_at      timestamptz not null default now()
);

create table ai.bots (
    id                   uuid primary key,
    name                 text not null,
    provider_id          text not null,
    provider_profile_key text references ai.provider_profiles (key) on delete restrict,
    instructions         text not null,
    example_role         text,
    boundary_id          uuid not null references work.boundaries (id) on delete restrict,
    created_at           timestamptz not null default now(),
    updated_at           timestamptz not null default now()
);

create table ai.bot_tasks (
    bot_id   uuid not null references ai.bots (id) on delete cascade,
    task_id  uuid not null references work.tasks (id) on delete cascade,
    position integer not null,
    primary key (bot_id, task_id)
);

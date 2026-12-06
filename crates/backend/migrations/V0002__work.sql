-- The work taxonomy (plan backend-postgres §3.5): boundaries and the tasks
-- inside them. The seeded rows come from dpl-workflows' compiled-in seed and
-- are brought up to date on every open; the operator's own rows are added
-- while the app runs. Ids are UUIDv7, made by the app.
create schema work;

create table work.boundaries (
    id         uuid primary key,
    slug       text not null unique,
    name       text not null,
    seeded     boolean not null default false,
    position   integer not null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create table work.tasks (
    id          uuid primary key,
    boundary_id uuid not null references work.boundaries (id) on delete cascade,
    slug        text not null,
    name        text not null,
    seeded      boolean not null default false,
    position    integer not null,
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now(),
    unique (boundary_id, slug)
);

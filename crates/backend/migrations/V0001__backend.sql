-- The backend's own record of which migrations it has applied. The runner
-- (src/migrate.rs) applies this file first, in the same transaction as its
-- row, and reads the table before applying anything newer.
create schema backend;

create table backend.migrations (
    version    integer primary key,
    name       text not null,
    sha256     text not null,
    applied_at timestamptz not null default now()
);

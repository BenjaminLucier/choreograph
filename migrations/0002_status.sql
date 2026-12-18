-- What each member is doing, as short lines it replaces whole. Deleting a member deletes its lines.
create table "status_entry" (
    "member_id" text not null references "member" ("id") on delete cascade,
    -- The order the member gave them in, from 0. Part of the key, so a list has no gaps or repeats.
    "position" integer not null check ("position" >= 0),
    -- The line itself. Its longest length is a setting (`limits.status_entry_chars`), so only
    -- emptiness is checked here.
    "text" text not null check (length("text") > 0),
    primary key ("member_id", "position")
) without rowid;

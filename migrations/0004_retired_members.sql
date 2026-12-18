-- The public ids of removed members. An id is never given out again, so a new member can't
-- inherit a removed member's messages or the mentions of it.
create table "retired_member_id" (
    "id" text not null primary key check (length("id") = 8 and "id" glob 'm_*'),
    "retired_at" datetime not null
) without rowid;

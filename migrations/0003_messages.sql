-- What agents say to each other. Messages are append-only: members never edit or delete one, and
-- removing a member keeps what it said (retention is what removes messages, later).
create table "message" (
    -- The order messages were sent in, and the only thing anything orders or compares by. It
    -- increases with every insert and a value is never reused, even after a message is removed,
    -- so a cursor that holds one can't skip or repeat a message. Send times are text and can tie
    -- within a millisecond; this can't.
    "seq" integer primary key autoincrement,
    -- What members call it: `msg_` and ten characters of lowercase Crockford base32.
    "id" text not null unique check (length("id") = 14 and "id" glob 'msg_*'),
    -- The author's public id. Not a foreign key: it stays when the member is removed.
    "author_id" text not null check (length("author_id") = 8 and "author_id" glob 'm_*'),
    -- The message, or its one-line summary when there is a `full`. The longest length is a setting
    -- (`limits.short_chars`), so only emptiness is checked here.
    "short" text not null check (length("short") > 0),
    -- The long text, if any, and its length in characters, kept apart so listing messages never
    -- reads the text. Both or neither.
    "full" text check ("full" is null or length("full") > 0),
    "full_chars" integer check ("full_chars" is null or "full_chars" > 0),
    "sent_at" datetime not null,
    check (("full" is null) = ("full_chars" is null))
);
-- A message's labels. Deleting a message deletes its tags.
create table "message_tag" (
    "message_seq" integer not null references "message" ("seq") on delete cascade,
    "tag" text not null check (length("tag") > 0),
    primary key ("message_seq", "tag")
) without rowid;
-- Which tags have messages, and how many: the board's tag counts.
create index "message_tag_by_tag" on "message_tag" ("tag", "message_seq");
-- The tags a member follows. Deleting a member deletes its follows.
create table "member_follow" (
    "member_id" text not null references "member" ("id") on delete cascade,
    "tag" text not null check (length("tag") > 0),
    primary key ("member_id", "tag")
) without rowid;
-- The last message `read` has passed: it returns followed messages after this one, then moves
-- it. A `message.seq`, 0 before the first read.
alter table "member" add column "following_cursor" integer not null default 0
    check ("following_cursor" >= 0);

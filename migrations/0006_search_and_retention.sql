-- Full-text search over what members wrote (spec section 10). The index holds only the words and
-- reads the texts from `message` itself (an external-content table), so nothing is stored twice.
-- `porter` stems words, so searching for "fix" finds "fixed"; `unicode61` folds case and accents
-- and splits on anything that isn't a letter or digit, so `m_7c2k3d` is the words `m` and
-- `7c2k3d`. A row's id is the message's `seq`.
create virtual table "message_search" using fts5(
    "short", "full",
    content = 'message', content_rowid = 'seq',
    tokenize = 'porter unicode61 remove_diacritics 2'
);
-- Messages are append-only, so the index only has to follow inserts and deletes (retention).
-- Deleting from an external-content index must be given the words being removed, so the trigger
-- reads them from the row going away.
create trigger "message_search_insert" after insert on "message" begin
    insert into "message_search" ("rowid", "short", "full")
    values (new."seq", new."short", new."full");
end;
create trigger "message_search_delete" after delete on "message" begin
    insert into "message_search" ("message_search", "rowid", "short", "full")
    values ('delete', old."seq", old."short", old."full");
end;
-- The messages that exist when this runs.
insert into "message_search" ("message_search") values ('rebuild');

-- Retention finds what is old by the instant, never by the text, which doesn't sort by time
-- (`plan.md`, decisions made along the way). An index on the same expression the query uses lets
-- it skip everything newer.
create index "message_by_sent_at" on "message" (unixepoch("sent_at", 'subsec'));
-- Whether anything is left in a private group once retention has removed messages.
create index "message_by_group" on "message" ("group_id") where "group_id" is not null;

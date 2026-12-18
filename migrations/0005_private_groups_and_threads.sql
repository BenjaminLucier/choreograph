-- Who can see a private message. A group is a fixed set of members, the author and the members in
-- `to`; its members are never added to or removed from. The same set is always the same group, so
-- `a` writing to `b` and `b` writing to `a` share one. A reply uses its root's group.
create table "private_group" (
    "id" integer primary key,
    -- The members' public ids, sorted and joined with commas: what identifies the set.
    "members" text not null unique check (length("members") > 0)
);
-- A group's members. Not a foreign key to `member`: a removed member's id stays, so the group
-- never changes and the id, which is never given out again, can't be inherited.
create table "private_group_member" (
    "group_id" integer not null references "private_group" ("id") on delete cascade,
    "member_id" text not null check (length("member_id") = 8 and "member_id" glob 'm_*'),
    primary key ("group_id", "member_id")
) without rowid;
create index "private_group_member_by_member" on "private_group_member" ("member_id", "group_id");

-- The message this one replies to, and the root of its thread: message ids, not `seq`s, and not
-- foreign keys, so a reply keeps both when retention removes the root (spec section 10).
alter table "message" add column "reply_to_id" text
    check ("reply_to_id" is null or ("reply_to_id" glob 'msg_*' and length("reply_to_id") = 14));
-- The root's own id on a root. The default is only for the rows that exist when the column is
-- added, which the next statement fixes.
alter table "message" add column "thread_id" text not null default ''
    check ("thread_id" = '' or ("thread_id" glob 'msg_*' and length("thread_id") = 14));
update "message" set "thread_id" = "id";
-- The private group that can see the message; null for a public message. A reply has its root's.
alter table "message" add column "group_id" integer references "private_group" ("id");
create index "message_by_thread" on "message" ("thread_id", "seq");
-- A thread's replies in order, and what lists public messages only.
create index "message_public" on "message" ("seq") where "group_id" is null;

-- The members a message mentions that exist: `@m_…` in `short` or `full`, resolved when it was
-- sent. Not a foreign key, like an author.
create table "message_mention" (
    "message_seq" integer not null references "message" ("seq") on delete cascade,
    "member_id" text not null check (length("member_id") = 8 and "member_id" glob 'm_*'),
    primary key ("message_seq", "member_id")
) without rowid;

-- A message that is for a member (spec section 5), made when the message is sent, and what the
-- member did with it. A row with no `acknowledged_at` is pending: `read` returns it until the
-- member acknowledges it or replies to it. Removing the member or the message removes the row.
create table "delivery" (
    "message_seq" integer not null references "message" ("seq") on delete cascade,
    "member_id" text not null references "member" ("id") on delete cascade,
    -- When it was first carried in one of the member's responses or returned by its `read`; null
    -- until then. `inbox` carries what has none, once.
    "seen_at" datetime,
    "acknowledged_at" datetime,
    -- At most one emoji, only on an acknowledged message; kept in its fully qualified form.
    "emoji" text check ("emoji" is null or length("emoji") > 0),
    primary key ("message_seq", "member_id"),
    check ("emoji" is null or "acknowledged_at" is not null)
) without rowid;
-- What is pending for a member, in message order.
create index "delivery_pending" on "delivery" ("member_id", "message_seq")
    where "acknowledged_at" is null;
-- What `inbox` has not carried yet.
create index "delivery_unseen" on "delivery" ("member_id", "message_seq") where "seen_at" is null;

-- Which messages each member can see (spec section 4): every member sees a public message, and
-- a private one is seen by the members of its group. The one place that rule is written: every
-- list or lookup that must show only what a member can see joins this on the caller's id and
-- the message's `seq` (`search`, in step 8, does too). Always give the member id, so a public
-- message isn't paired with every member.
create view "message_visible" ("member_id", "message_seq") as
    select mem."id", m."seq" from "message" m cross join "member" mem
    where m."group_id" is null
    union all
    select g."member_id", m."seq" from "message" m
    join "private_group_member" g on g."group_id" = m."group_id";

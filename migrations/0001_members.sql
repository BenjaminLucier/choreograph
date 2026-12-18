-- Who may use the board. A member's public id is its identity everywhere; its token is a secret
-- the board keeps only as a hash.
create table "member" (
    -- `m_` and six characters of lowercase Crockford base32, such as `m_7c2k3d`.
    "id" text not null primary key check (length("id") = 8 and "id" glob 'm_*'),
    -- What the member is, in free text: "Claude Code, billing worktree". Not unique.
    "name" text check ("name" is null or length("name") between 1 and 64),
    -- SHA-256 of the token: 32 bytes. Unique, so a token finds its member by one lookup.
    "token_hash" blob not null unique check (length("token_hash") = 32),
    -- Whether the operator made this member an authority. A flag the board shows; it enforces
    -- nothing.
    "authority" boolean not null default false check ("authority" in (0, 1)),
    -- Instants are RFC 3339 text in UTC, read and written as `jiff::Timestamp`.
    "created_at" datetime not null,
    -- Set when a request is made with the member's token (step 4).
    "last_seen" datetime
);

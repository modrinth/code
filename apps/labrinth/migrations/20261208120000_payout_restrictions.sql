CREATE TABLE payout_restrictions (
    user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    restriction TEXT NOT NULL
);

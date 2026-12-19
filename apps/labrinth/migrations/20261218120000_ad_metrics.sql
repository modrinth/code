CREATE TABLE ad_metrics (
    day date PRIMARY KEY,
    impressions bigint NOT NULL,
    requests bigint NOT NULL,
    revenue numeric(40, 20) NOT NULL,
    cpm numeric(40, 20) NOT NULL,
    recorded timestamptz NOT NULL DEFAULT now()
);

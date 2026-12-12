CREATE TABLE staff (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  phone TEXT,
  username TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('admin', 'staff')),
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE customers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  phone TEXT NOT NULL UNIQUE,
  gender TEXT CHECK (gender IN ('male', 'female', 'other') OR gender IS NULL),
  note TEXT,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE cards (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  customer_id INTEGER NOT NULL UNIQUE REFERENCES customers(id),
  card_no TEXT NOT NULL UNIQUE,
  balance_cents INTEGER NOT NULL DEFAULT 0,
  total_recharge_cents INTEGER NOT NULL DEFAULT 0 CHECK (total_recharge_cents >= 0),
  total_consume_cents INTEGER NOT NULL DEFAULT 0 CHECK (total_consume_cents >= 0),
  last_consume_at TEXT,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'frozen', 'closed')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE transactions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  card_id INTEGER NOT NULL REFERENCES cards(id),
  customer_id INTEGER NOT NULL REFERENCES customers(id),
  type TEXT NOT NULL CHECK (type IN ('recharge', 'consume', 'refund', 'adjust')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  gift_cents INTEGER NOT NULL DEFAULT 0 CHECK (gift_cents >= 0),
  balance_delta_cents INTEGER NOT NULL,
  balance_after_cents INTEGER NOT NULL,
  pay_method TEXT CHECK (pay_method IN ('cash', 'wechat', 'alipay', 'bank_card', 'other') OR pay_method IS NULL),
  operator_id INTEGER NOT NULL REFERENCES staff(id),
  related_transaction_id INTEGER REFERENCES transactions(id),
  status TEXT NOT NULL DEFAULT 'completed' CHECK (status IN ('completed', 'voided')),
  note TEXT,
  idempotency_key TEXT UNIQUE,
  created_at TEXT NOT NULL,
  CHECK (
    (type = 'recharge'
      AND amount_cents > 0
      AND balance_delta_cents = amount_cents + gift_cents
      AND pay_method IS NOT NULL
      AND related_transaction_id IS NULL)
    OR
    (type = 'consume'
      AND amount_cents > 0
      AND gift_cents = 0
      AND balance_delta_cents = -amount_cents
      AND pay_method IS NULL
      AND related_transaction_id IS NULL)
    OR
    (type = 'refund'
      AND amount_cents > 0
      AND gift_cents = 0
      AND balance_delta_cents = amount_cents
      AND pay_method IS NULL
      AND related_transaction_id IS NOT NULL)
    OR
    (type = 'adjust'
      AND amount_cents > 0
      AND gift_cents = 0
      AND balance_delta_cents <> 0
      AND ABS(balance_delta_cents) = amount_cents
      AND pay_method IS NULL)
  )
);

CREATE TABLE audit_logs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  operator_id INTEGER REFERENCES staff(id),
  action TEXT NOT NULL,
  target_type TEXT,
  target_id INTEGER,
  detail_json TEXT,
  result TEXT NOT NULL CHECK (result IN ('success', 'failure')),
  created_at TEXT NOT NULL
);

CREATE INDEX idx_customers_name ON customers(name);
CREATE INDEX idx_transactions_card_created ON transactions(card_id, created_at);
CREATE INDEX idx_transactions_customer_created ON transactions(customer_id, created_at);
CREATE INDEX idx_transactions_type_created ON transactions(type, created_at);
CREATE INDEX idx_transactions_operator_created ON transactions(operator_id, created_at);
CREATE INDEX idx_transactions_related ON transactions(related_transaction_id);
CREATE INDEX idx_audit_created ON audit_logs(created_at);
CREATE INDEX idx_audit_operator_created ON audit_logs(operator_id, created_at);
CREATE INDEX idx_audit_target ON audit_logs(target_type, target_id);

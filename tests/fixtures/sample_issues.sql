-- Fixture covering every rule in the analyzer.
-- Run: cargo run -- tests/fixtures/sample_issues.sql

-- Should trigger: select-star
SELECT * FROM users WHERE id = 1;

-- Should trigger: missing-where-update (CRITICAL)
UPDATE users SET status = 'inactive';

-- Should trigger: missing-where-delete (CRITICAL)
DELETE FROM sessions;

-- Should trigger: like-leading-wildcard
SELECT id, email FROM users WHERE email LIKE '%@gmail.com';

-- Should trigger: function-on-indexed-column
SELECT id FROM users WHERE LOWER(email) = 'jane@example.com';

-- Should trigger: or-chain-should-be-in (3 ORs on the same column)
SELECT id, name FROM products WHERE category_id = 1 OR category_id = 2 OR category_id = 5;

-- Should trigger: missing-limit
SELECT id, name FROM products;

-- Should trigger: cartesian-join (CRITICAL) - comma join, no WHERE
SELECT orders.id, customers.name FROM orders, customers;

-- Should trigger: nothing (clean query)
SELECT id, name, email FROM users WHERE id = 42 LIMIT 1;

-- N+1 pattern: same shape repeated, should trigger n-plus-one (CRITICAL) on the group
SELECT * FROM comments WHERE post_id = 1;
SELECT * FROM comments WHERE post_id = 2;
SELECT * FROM comments WHERE post_id = 3;
SELECT * FROM comments WHERE post_id = 4;

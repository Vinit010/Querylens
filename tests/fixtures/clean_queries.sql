-- Fixture of queries that SHOULD be clean (no findings) — useful for
-- catching false positives. If any of these trigger a finding, that's a
-- bug in the corresponding rule.

SELECT id, name, email FROM users WHERE id = 42 LIMIT 1;

SELECT u.id, u.name, o.total
FROM users u
JOIN orders o ON o.user_id = u.id
WHERE u.id = 42;

UPDATE users SET status = 'inactive' WHERE id = 42;

DELETE FROM sessions WHERE expires_at < NOW();

SELECT id FROM products WHERE name LIKE 'Acme%';

SELECT id FROM products WHERE category_id IN (1, 2, 5);

SELECT COUNT(*) FROM orders WHERE status = 'pending';

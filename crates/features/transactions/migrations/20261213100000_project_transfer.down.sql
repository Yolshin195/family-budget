-- Откат перевода между проектами: его стороны удаляются (проводки и позиции — каскадом).
DROP INDEX IF EXISTS fb_transactions_transfer_uniq;
ALTER TABLE fb_transactions DROP CONSTRAINT IF EXISTS fb_transactions_project_link;
DELETE FROM fb_transactions WHERE tx_kind = 'PROJECT_TRANSFER';
ALTER TABLE fb_transactions
    DROP COLUMN transfer_id,
    DROP COLUMN peer_project_id,
    DROP COLUMN peer_amount,
    DROP COLUMN peer_currency;
ALTER TABLE fb_transactions DROP CONSTRAINT fb_transactions_tx_kind_check;
ALTER TABLE fb_transactions
    ADD CONSTRAINT fb_transactions_tx_kind_check CHECK (tx_kind IN ('EXPENSE', 'INCOME', 'TRANSFER', 'OPENING'));

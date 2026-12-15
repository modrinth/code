INSERT INTO notifications_types
	(name, delivery_priority, expose_in_user_preferences, expose_in_site_notifications)
VALUES
	('payout_restricted', 2, FALSE, FALSE),
	('payout_restricted_hard', 2, FALSE, FALSE),
	('payout_restricted_region', 2, FALSE, FALSE);

INSERT INTO users_notifications_preferences (user_id, channel, notification_type, enabled)
VALUES
	(NULL, 'email', 'payout_restricted', TRUE),
	(NULL, 'email', 'payout_restricted_hard', TRUE),
	(NULL, 'email', 'payout_restricted_region', TRUE);

INSERT INTO notifications_templates
	(channel, notification_type, subject_line, body_fetch_url, plaintext_fallback)
VALUES
	(
		'email',
		'payout_restricted',
		'You''re no longer eligible for the Modrinth Rewards Program',
		'https://modrinth.com/_internal/templates/email/payout-restricted',
		CONCAT(
			'Hi {user.name},',
			CHR(10),
			CHR(10),
			'We''ve determined that your account is not eligible to take part in the Rewards Program. You can no longer withdraw revenue. Any existing balance will remain in your account.',
			CHR(10),
			CHR(10),
			'Reason: {payoutrestriction.reason}',
			CHR(10),
			CHR(10),
			'Rewards Program Terms: https://modrinth.com/legal/cmp',
			CHR(10),
			CHR(10),
			'If you think this is a mistake, please contact us through our support portal at https://support.modrinth.com',
			CHR(10),
			CHR(10),
			'The Modrinth Team'
		)
	),
	(
		'email',
		'payout_restricted_hard',
		'You''re no longer eligible for the Modrinth Rewards Program',
		'https://modrinth.com/_internal/templates/email/payout-restricted-hard',
		CONCAT(
			'Hi {user.name},',
			CHR(10),
			CHR(10),
			'We''ve determined that your account is not eligible to take part in the Rewards Program. Your account can no longer earn revenue or withdraw any existing revenue in your balance.',
			CHR(10),
			CHR(10),
			'Reason: {payoutrestriction.reason}',
			CHR(10),
			CHR(10),
			'Rewards Program Terms: https://modrinth.com/legal/cmp',
			CHR(10),
			CHR(10),
			'The Modrinth Team'
		)
	),
	(
		'email',
		'payout_restricted_region',
		'Withdrawals are unavailable on your Modrinth account',
		'https://modrinth.com/_internal/templates/email/payout-restricted-region',
		CONCAT(
			'Hi {user.name},',
			CHR(10),
			CHR(10),
			'Your account was used in a country or region our payment provider isn''t allowed to send payouts to, so withdrawals from the Rewards Program are no longer available on your account.',
			CHR(10),
			CHR(10),
			'Your projects will remain monetized and you will still be able to view the revenue earned from the Rewards Program.',
			CHR(10),
			CHR(10),
			'Rewards Program Terms: https://modrinth.com/legal/cmp',
			CHR(10),
			CHR(10),
			'If you think this is a mistake, please contact us through our support portal at https://support.modrinth.com',
			CHR(10),
			CHR(10),
			'The Modrinth Team'
		)
	);

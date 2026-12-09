INSERT INTO notifications_types
	(name, delivery_priority, expose_in_user_preferences, expose_in_site_notifications)
VALUES
	('payout_restricted', 2, FALSE, FALSE);

INSERT INTO users_notifications_preferences (user_id, channel, notification_type, enabled)
VALUES
	(NULL, 'email', 'payout_restricted', TRUE);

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
			'We''ve determined that your account is not eligible to take part in the Rewards Program, so you can no longer withdraw revenue from your account.',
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

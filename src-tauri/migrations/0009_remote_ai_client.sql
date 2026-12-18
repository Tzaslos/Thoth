INSERT INTO app_settings(key,value) VALUES
    ('assistant_ai_connection_mode','local'),
    ('assistant_remote_ai_endpoint',''),
    ('assistant_remote_ai_client_id','')
ON CONFLICT(key) DO NOTHING;

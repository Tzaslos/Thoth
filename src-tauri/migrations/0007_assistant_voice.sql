CREATE TABLE assistant_client_identity (
    identity_id TEXT PRIMARY KEY NOT NULL CHECK (identity_id = 'thoth-desktop-assistant'),
    identity_type TEXT NOT NULL CHECK (identity_type = 'desktop'),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
INSERT INTO assistant_client_identity(identity_id,identity_type) VALUES('thoth-desktop-assistant','desktop');

CREATE TABLE assistant_permissions (
    identity_id TEXT NOT NULL REFERENCES assistant_client_identity(identity_id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission IN ('market.read','market.history.read','market.analytics.read','sources.read','collection.status.read')),
    allowed INTEGER NOT NULL CHECK (allowed IN (0,1)),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY(identity_id,permission)
);
INSERT INTO assistant_permissions(identity_id,permission,allowed) VALUES
    ('thoth-desktop-assistant','market.read',1),
    ('thoth-desktop-assistant','market.history.read',1),
    ('thoth-desktop-assistant','market.analytics.read',1),
    ('thoth-desktop-assistant','sources.read',1),
    ('thoth-desktop-assistant','collection.status.read',1);
ALTER TABLE network_audit ADD COLUMN assistant_identity_id TEXT REFERENCES assistant_client_identity(identity_id);

CREATE TABLE assistant_conversations (
    conversation_id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK(length(title) BETWEEN 1 AND 160),
    model_id TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX idx_assistant_conversations_updated ON assistant_conversations(updated_at DESC);

CREATE TABLE assistant_messages (
    message_id TEXT PRIMARY KEY NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES assistant_conversations(conversation_id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK(role IN ('user','assistant','tool')),
    content TEXT NOT NULL CHECK(length(content)<=100000),
    model_id TEXT,
    tool_name TEXT,
    tool_call_id TEXT,
    tool_calls_json TEXT,
    tool_data_json TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX idx_assistant_messages_conversation ON assistant_messages(conversation_id,created_at,message_id);

CREATE TABLE assistant_model_capabilities (
    model_id TEXT PRIMARY KEY NOT NULL,
    tool_calling_supported INTEGER NOT NULL CHECK(tool_calling_supported IN (0,1)),
    tested_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    failure_reason TEXT
);

CREATE TABLE assistant_audio_files (
    file_id TEXT PRIMARY KEY NOT NULL,
    file_name TEXT NOT NULL UNIQUE CHECK(file_name GLOB '[0-9a-fA-F-]*.wav'),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX idx_assistant_audio_retention ON assistant_audio_files(created_at);

INSERT INTO app_settings(key,value) VALUES
    ('assistant_lemonade_endpoint','http://127.0.0.1:13305'),
    ('assistant_model_id','gemma4-it-e4b-FLM'),
    ('assistant_temperature','0.2'),
    ('assistant_max_response_tokens','1200'),
    ('assistant_context_limit','16000'),
    ('assistant_history_enabled','true'),
    ('assistant_retention_days','365'),
    ('assistant_whisper_model_id','whisper-v3-turbo-FLM'),
    ('assistant_input_language','auto'),
    ('assistant_recording_limit_seconds','120'),
    ('assistant_tts_provider','auto'),
    ('assistant_elevenlabs_enabled','false'),
    ('assistant_elevenlabs_consent','false'),
    ('assistant_elevenlabs_voice_id',''),
    ('assistant_elevenlabs_model_id','eleven_multilingual_v2'),
    ('assistant_kokoro_enabled','true'),
    ('assistant_kokoro_voice','af_heart'),
    ('assistant_auto_fallback','true'),
    ('assistant_speaking_speed','1.0'),
    ('assistant_playback_volume','0.8'),
    ('assistant_audio_retention','false')
ON CONFLICT(key) DO NOTHING;

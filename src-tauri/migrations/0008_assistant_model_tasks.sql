CREATE TABLE assistant_model_task_capabilities (
    model_id TEXT NOT NULL CHECK(length(model_id) BETWEEN 1 AND 200),
    task_type TEXT NOT NULL CHECK(task_type IN ('chat','tool_calling','transcription','tts')),
    test_status TEXT NOT NULL CHECK(test_status IN ('passed','failed')),
    tested_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    failure_classification TEXT,
    failure_message TEXT CHECK(failure_message IS NULL OR length(failure_message)<=1000),
    PRIMARY KEY(model_id,task_type)
);

INSERT INTO assistant_model_task_capabilities(model_id,task_type,test_status,tested_at,failure_classification,failure_message)
SELECT model_id,'tool_calling',CASE WHEN tool_calling_supported=1 THEN 'passed' ELSE 'failed' END,
       tested_at,CASE WHEN tool_calling_supported=1 THEN NULL ELSE 'legacy_failure' END,
       CASE WHEN length(failure_reason)<=1000 THEN failure_reason ELSE substr(failure_reason,1,1000) END
FROM assistant_model_capabilities;

INSERT INTO app_settings(key,value) VALUES ('assistant_kokoro_model_id','kokoro-v1')
ON CONFLICT(key) DO NOTHING;

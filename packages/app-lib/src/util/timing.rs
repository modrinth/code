use std::time::Instant;

pub(crate) struct StageTimer {
    operation: &'static str,
    instance_id: String,
    started: Instant,
    last: Instant,
}

impl StageTimer {
    pub(crate) fn new(operation: &'static str, instance_id: &str) -> Self {
        let now = Instant::now();
        Self {
            operation,
            instance_id: instance_id.to_owned(),
            started: now,
            last: now,
        }
    }

    pub(crate) fn mark(&mut self, stage: &'static str) {
        let now = Instant::now();
        tracing::info!(
            target: "theseus::content_timing",
            operation = self.operation,
            instance_id = %self.instance_id,
            stage,
            stage_ms = now.duration_since(self.last).as_secs_f64() * 1000.0,
            total_ms = now.duration_since(self.started).as_secs_f64() * 1000.0,
            "content timing"
        );
        self.last = now;
    }
}

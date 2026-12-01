use async_trait::async_trait;
use graph_flow::{Context, NextAction, Task, TaskResult};

pub struct LlmResponse;

#[async_trait]
impl Task for LlmResponse {
    fn id(&self) -> &str {
        "llm_task"
    }

    async fn run(&self, context: Context) -> graph_flow::Result<TaskResult> {
        // println!("result: {}", con)
        Ok(TaskResult::new(None, NextAction::End))
    }
}

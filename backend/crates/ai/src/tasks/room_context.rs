use async_trait::async_trait;
use graph_flow::{Context, NextAction, Task, TaskResult};

pub struct RoomContext;

#[async_trait]
impl Task for RoomContext {
    fn id(&self) -> &str {
        "room_context_task"
    }

    async fn run(&self, context: Context) -> graph_flow::Result<TaskResult> {
        Ok(TaskResult::new(None, NextAction::Continue))
    }
}

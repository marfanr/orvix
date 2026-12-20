use async_trait::async_trait;
use chrono::{DateTime, Utc};
use graph_flow::{Context, NextAction, Task, TaskResult};

use crate::core::RoomContext;

pub struct GatheringTask {
    pub ctx: RoomContext,
}

#[async_trait]
impl Task for GatheringTask {
    fn id(&self) -> &str {
        "gather_task"
    }

    async fn run(&self, context: Context) -> graph_flow::Result<TaskResult> {
        let latest_messages = self.ctx.latest_messages.load_full();
        if let Some(msg) = latest_messages {
            // let all_msgs : Vec<String> = msg.iter()
            // .map(|f| {
            //     let dt: DateTime<Utc> =
            //         DateTime::from_timestamp(f.time, 0).expect("invalid timestamp");

            //     format!("({}) {}: {}", dt.to_rfc3339(), f.target, f.msg)
            // }).collect();
            // let msg_context = all_msgs.join("\n");
            context.set("room_chat_history", msg)?;
        }

        Ok(TaskResult::new(None, NextAction::Continue))
    }
}

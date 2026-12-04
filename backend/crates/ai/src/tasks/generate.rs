use std::env;

use async_trait::async_trait;
use graph_flow::{Context, GraphError, NextAction, Task, TaskResult};
use rig_core::{completion::CompletionRequest, providers::openai::OpenAI};

pub struct GenerateTask {
    pub client: OpenAI,
}

#[async_trait]
impl Task for GenerateTask {
    fn id(&self) -> &str {
        "generate_task"
    }

    async fn run(&self, context: Context) -> graph_flow::Result<TaskResult> {
        let input = context.get_chat_history();

        // AI Chat histrory
        
        // room chat history
        // if let Someroom_chat_history = context.get("room_chat_history");
        
        
        let last: Vec<String> = input
            .last_messages(50usize)
            .map(|f| f.content.to_string())
            .collect();

        let model = env::var("LLM_MODEL").expect("LLM_MODEL not defined");

        let chat = self.client.chat(model);

        let param = serde_json::json!({ "stream": false });
        let req = CompletionRequest::new(last.first().unwrap()).additional_params(param);

        let response = chat
            .call(req)
            .await
            .map_err(|e| GraphError::TaskExecutionFailed(e.to_string()))?;

        context.add_assistant_message(response.text());

        Ok(TaskResult::new(Some(response.text()), NextAction::End))
    }
}

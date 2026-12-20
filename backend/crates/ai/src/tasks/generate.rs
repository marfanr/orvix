use std::env;

use async_trait::async_trait;
use common::ChatMessage;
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

        tracing::info!("called generate task");

        let emb_model = env::var("LLM_MODEL_EMBEDDING").expect("LLM_MODEL_EMBEDDING not defined");
        let embedding_model = self.client.embedding(emb_model, None);

        if let Some(room_chat_history) = context.get::<Vec<ChatMessage>>("room_chat_history") {
            let res = embedding_model
                .embed_text(&room_chat_history.first().unwrap().msg.to_string())
                .await;

            match res {
                Ok(r) => tracing::info!("embedd result : {:#?}", r.vec),
                Err(e) => tracing::error!("embeed error {}", e),
            };
        }

        let last: Vec<String> = input
            .last_messages(50usize)
            .map(|f| f.content.to_string())
            .collect();

        let model = env::var("LLM_MODEL").expect("LLM_MODEL not defined");

        let chat = self.client.completion(model);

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

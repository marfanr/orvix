// SPDX-FileCopyrightText: 2026 Mohammad Arfan
//
// SPDX-License-Identifier: AGPL-3.0

use std::{env, sync::Arc};

use arc_swap::ArcSwapOption;
use graph_flow::{FlowRunner, GraphBuilder, InMemorySessionStorage, Session, SessionStorage, Task};
use rig_core::providers::openai::OpenAIConfig;
use uuid::Uuid;

use crate::{
    AiError,
    tasks::{gathering::GatheringTask, generate::GenerateTask},
};

pub struct LangCore {
    storage: Arc<InMemorySessionStorage>,
    runner: FlowRunner,
    room_id: Uuid,
    ctx: RoomContext,
}

// this is alternative struct for rerieving data from RoomSfu to avoid a cyclic dependency
// as it cannot be imported directly from the media crate
#[derive(Clone)]
pub struct RoomContext {
    pub latest_messages: Arc<ArcSwapOption<Vec<common::ChatMessage>>>,
}

impl LangCore {
    pub async fn new(room_id: Uuid, ctx: RoomContext) -> Result<Self, AiError> {
        let provider = env::var("LLM_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
        let base_url = env::var("LLM_URL")?;

        let api_key = match provider.trim() {
            "openai" => env::var("LLM_TOKEN")?,
            _ => env::var("LLM_TOKEN").unwrap_or_else(|_| "ollama".to_string()),
        };

        let client = OpenAIConfig::new(api_key.trim().to_string())
            .with_base_url(base_url.trim().trim_end_matches('/'))
            .client();

        let generate_task = Arc::new(GenerateTask {
            client: client.clone(),
        });
        let generate_task_id = generate_task.id();

        let gathering_task = Arc::new(GatheringTask { ctx: ctx.clone() });
        let gathering_task_id = gathering_task.id();

        let graph = Arc::new(
            GraphBuilder::new("ai_core")
                .add_task(gathering_task.clone())
                .add_task(generate_task.clone())
                .add_edge(gathering_task_id, generate_task_id)
                .build()?,
        );

        let session_storage = Arc::new(InMemorySessionStorage::new());
        let flow_runner = FlowRunner::new(graph.clone(), session_storage.clone());
        let session = Session::new_from_task(room_id.to_string(), generate_task_id);
        session_storage.save(session).await?;

        Ok(Self {
            storage: session_storage.clone(),
            runner: flow_runner,
            room_id,
            ctx,
        })
    }

    pub async fn call(&self, input: impl Into<String>) -> Result<String, AiError> {
        tracing::info!("called core");
        let session = self
            .storage
            .get(&self.room_id.to_string())
            .await?
            .ok_or_else(|| AiError("session not found".into()))?;

        session.context.add_user_message(input.into());
        self.storage.save(session).await?;

        let res = self.runner.run(&self.room_id.to_string()).await?;

        res.response
            .ok_or_else(|| AiError("Llm returned no reply".into()))
    }
}

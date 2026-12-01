// SPDX-FileCopyrightText: 2026 Mohammad Arfan
//
// SPDX-License-Identifier: AGPL-3.0

use std::env::VarError;

use graph_flow::GraphError;

mod constant;
pub mod core;
pub mod onnx;
pub mod stt;
mod tasks;
pub mod tts;

pub use constant::AI_NAME;

pub struct AiError(pub String);

impl From<VarError> for AiError {
    fn from(value: VarError) -> Self {
        Self {
            0: value.to_string(),
        }
    }
}

impl From<AiError> for Box<dyn std::error::Error + Send + Sync> {
    fn from(value: AiError) -> Self {
        Box::new(std::io::Error::other(value.0))
    }
}

impl From<GraphError> for AiError {
    fn from(value: GraphError) -> Self {
        Self {
            0: value.to_string(),
        }
    }
}

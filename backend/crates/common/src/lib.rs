// SPDX-FileCopyrightText: 2026 Mohammad Arfan
//
// SPDX-License-Identifier: AGPL-3.0

pub mod db;
pub mod ffmpeg;
pub mod logger;
pub mod telemetry;
pub mod utils;

#[derive(sonic_rs::Deserialize, sonic_rs::Serialize, Debug, Clone, Default)]
pub struct ChatMessage {
    pub target: String,
    pub msg: String,
    pub time: i64,
}
